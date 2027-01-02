//! CvTeam: war & peace, contact, open borders, defensive pacts, force peace, vassals,
//! war weariness; plus the `CvTeamAI` war-plan and contact-counter bookkeeping that rules
//! code reads and writes (`AI_setWarPlan`, `AI_isSneakAttackReady`, `AI_doCounter`, ...).

use super::{civ_team_ids, is_option};
use crate::defs::*;
use crate::controller::AiHook;
use crate::game::Game;
use crate::ids::*;
use crate::casus_belli::WarCtx;
use crate::raid_war::{RaidSide, RaidWarEnd, WarKind};
use crate::structs::*;
use crate::utils::set_trade_item;
use ffh_data::*;

/// C++ `GET_PLAYER(getLeaderID())` where the C++ dereferences the leader unchecked (a team
/// always has a member slot; C++ would index `NO_PLAYER` otherwise).
fn leader_of(g: &Game, t: TeamId) -> PlayerId {
    g.team_get_leader_id(t).expect("CvTeam::getLeaderID: team without a player")
}

/// C++ walk over a deal's `CLinkList<TradeData>`: does `list` hold an item of one of `items`?
fn has_trade_item(list: &[TradeData], items: &[TradeableItem]) -> bool {
    list.iter().any(|trade| items.contains(&trade.item_type))
}

/// Python `CvGameUtils.canDeclareWar(argsList)`, called by `CvTeam::canDeclareWar` only when
/// `USE_CAN_DECLARE_WAR_CALLBACK` is set (FFH2's python_callback_defines.jsonc sets it to 0).
/// FFH2 returns True.
fn py_can_declare_war(_g: &Game, _team: TeamId, _other: TeamId) -> bool {
    true
}

/// C++ `CvGameAI::AI_makeAssignWorkDirty` (no CvGame method for it yet): every alive player's
/// cities are flagged for citizen reassignment (governor bookkeeping).
fn game_ai_make_assign_work_dirty(g: &mut Game) {
    for p in g.player_ids() {
        if g.players[p].alive {
            g.player_ai_make_assign_work_dirty(p);
        }
    }
}

/// One `changeNumOutsideUnits` pass of `CvTeam::setVassal` over the units of `master`'s alive
/// players (C++ `eIndex`): every unit outside its own team's and its vassals' territory counts
/// `change` (FfH: summons, i.e. units with a duration, are never counted).
fn change_master_outside_units(g: &mut Game, master: TeamId, change: i32) {
    for p in g.player_ids() {
        if g.players[p].alive && g.players[p].team == master {
            for i in 0..g.players[p].units.len() {
                let u = g.players[p].units[i];
                let unit_team = g.unit_get_team(u);
                let plot_team = g.plot_get_team(g.unit_plot(u));
                if Some(unit_team) != plot_team && plot_team.map_or(true, |pt| !g.teams[pt].vassal[unit_team]) {
                    //FfH: Modified by Kael 04/19/2009
                    if g.units[u].duration == 0 {
                        // CvPlayer::changeNumOutsideUnits (the C++ side effect is UI only)
                        g.players[p].num_outside_units += change;
                    }
                    //FfH: End Modify
                }
            }
        }
    }
}

/// Why a team cannot declare war, or change war or peace (`Game::team_declare_war_refusal`,
/// `Game::team_war_peace_refusal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarRefusal {
    /// The team itself.
    Own,
    /// A crusade's Host (either side) is at war with its crusade's enemies only.
    CrusadeHost,
    /// One of the teams is not alive.
    Dead,
    /// At war already: a war of conquest (a raid war can be declared into a war), or for a raid
    /// (`team_declare_raid_refusal`) a war of either kind.
    AtWar,
    /// The teams have not met.
    NotMet,
    /// A peace treaty with this team holds (the target, or its master).
    Peace(TeamId),
    /// A truce with this team holds (the target, or its master).
    Truce(TeamId),
    /// The game option No Changing War or Peace.
    NoChangingWarPeace,
    /// Permanent war or peace with this team (the target, or a vassal's master).
    Permanent(TeamId),
    /// The team is a vassal: its master decides its wars.
    WeAreVassal,
    /// The target is the team's own vassal.
    OurVassal,
    /// The target is a vassal: war is declared on its master.
    TheyAreVassal,
    /// The game option Always Peace.
    AlwaysPeace,
    /// The rules' Python `canDeclareWar` (FFH2's always allows).
    Script,
}

impl Game {
    // ------------------------------------------------------------------
    // War and peace
    // ------------------------------------------------------------------

    /// Not in C++: does a truce hold between teams `t` and `other`? A truce is a span of turns
    /// (`Team::truce_until`, kept the same on both teams) during which there is no war between
    /// the two: neither can declare it (`team_can_declare_war`), the declarations other wars drag
    /// in skip it, and their always-hostile units are not enemies of each
    /// other. The Judgment of Junil card (docs/CARDS.md, "Truces") is what sets it today.
    pub fn team_has_truce(&self, t: TeamId, other: TeamId) -> bool {
        t != other && self.teams[t].truce_until[other] > self.game_turn()
    }

    /// Not in C++: do the game's options forbid every new war between civilizations (Permanent War
    /// or Peace, Always Peace)? [`Self::team_declare_war_refusal`] asks each itself; a rule that
    /// declares a war without that gate asks this (the casts, `ffh/cast_war.rs`).
    pub fn options_bar_new_war(&self) -> bool {
        self.is_option(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE) || self.is_option(GameOptionType::GAMEOPTION_ALWAYS_PEACE)
    }

    /// Not in C++: the game option that holds a war between teams `t` and `other` for the length of
    /// the game, so that nothing ends it alone: Permanent War or Peace, or Always War between a human
    /// (or a human's vassal, whose wars are its master's) and an AI, which [`Game::update_war`] would
    /// declare again. Ordinary diplomacy asks each itself (`player_can_speak_to`); a scripted peace
    /// asks this.
    pub fn options_bar_peace(&self, t: TeamId, other: TeamId) -> Option<GameOptionType> {
        if self.is_option(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE) {
            return Some(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE);
        }
        let human = |a: TeamId| self.team_ids().any(|b| (b == a || self.teams[a].vassal[b]) && self.team_is_human(b));
        (self.is_option(GameOptionType::GAMEOPTION_ALWAYS_WAR) && human(t) != human(other)).then_some(GameOptionType::GAMEOPTION_ALWAYS_WAR)
    }

    /// C++ `CvTeam::canChangeWarPeace` (default `bAllowVassal = false`).
    pub fn team_can_change_war_peace(&self, t: TeamId, other: TeamId, allow_vassal: bool) -> bool {
        self.team_war_peace_refusal(t, other, allow_vassal).is_none()
    }

    /// Why team `t` cannot change war or peace with `other` ([`Self::team_can_change_war_peace`]):
    /// the first check that fails; `None` when it can.
    pub fn team_war_peace_refusal(&self, t: TeamId, other: TeamId, allow_vassal: bool) -> Option<WarRefusal> {
        if is_option(self, GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE) {
            return Some(WarRefusal::NoChangingWarPeace);
        }

        if other == t {
            return Some(WarRefusal::Own);
        }

        if self.teams[t].permanent_war_peace[other] || self.teams[other].permanent_war_peace[t] {
            return Some(WarRefusal::Permanent(other));
        }

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) {
                let k = &self.teams[o];
                if k.vassal[t] && k.permanent_war_peace[other] {
                    return Some(WarRefusal::Permanent(other));
                }

                if k.vassal[other] && k.permanent_war_peace[t] {
                    return Some(WarRefusal::Permanent(o));
                }
            }
        }

        if self.team_is_a_vassal(t) {
            return Some(WarRefusal::WeAreVassal);
        }

        if allow_vassal {
            if self.teams[other].vassal[t] {
                return Some(WarRefusal::OurVassal);
            }
        } else if self.team_is_a_vassal(other) {
            return Some(WarRefusal::TheyAreVassal);
        }

        None
    }

    /// C++ `CvTeam::canDeclareWar` (includes the `canDeclareWar` Python callback when
    /// `USE_CAN_DECLARE_WAR_CALLBACK` is set).
    pub fn team_can_declare_war(&self, t: TeamId, other: TeamId) -> bool {
        self.team_declare_war_refusal(t, other).is_none()
    }

    /// Why team `t` cannot declare war on `other` ([`Self::team_can_declare_war`]): the first
    /// check that fails, in the gate's order; `None` when it can.
    pub fn team_declare_war_refusal(&self, t: TeamId, other: TeamId) -> Option<WarRefusal> {
        if other == t {
            return Some(WarRefusal::Own);
        }

        // Not in C++: a crusade Host's wars are its crusade's only (docs/CRUSADE.md).
        if self.team_is_crusade_host(t) || self.team_is_crusade_host(other) {
            return Some(WarRefusal::CrusadeHost);
        }

        if !self.team_is_alive(t) || !self.team_is_alive(other) {
            return Some(WarRefusal::Dead);
        }

        // docs/RAIDS.md, section 13: a raid war can be declared into a war.
        if self.teams[t].at_war[other] && !self.team_in_raid_war(t, other) {
            return Some(WarRefusal::AtWar);
        }

        if !self.teams[t].has_met[other] {
            return Some(WarRefusal::NotMet);
        }

        if self.teams[t].force_peace[other] {
            return Some(WarRefusal::Peace(other));
        }

        for o in self.team_ids() {
            if o != other && o != t && self.teams[other].vassal[o] && self.teams[t].force_peace[o] {
                return Some(WarRefusal::Peace(o));
            }
        }

        // Card: Judgment of Junil (docs/CARDS.md): no war while a truce holds, nor on the vassal of
        // a master under truce (the war would reach the master).
        if self.team_has_truce(t, other) {
            return Some(WarRefusal::Truce(other));
        }
        for o in self.team_ids() {
            if o != other && o != t && self.teams[other].vassal[o] && self.team_has_truce(t, o) {
                return Some(WarRefusal::Truce(o));
            }
        }

        if let Some(r) = self.team_war_peace_refusal(t, other, true) {
            return Some(r);
        }

        if self.is_option(GameOptionType::GAMEOPTION_ALWAYS_PEACE) {
            return Some(WarRefusal::AlwaysPeace);
        }

        if self.d.defines.use_can_declare_war_callback != 0 {
            // C++ `if (lResult == 0) return false;`
            if !py_can_declare_war(self, t, other) {
                return Some(WarRefusal::Script);
            }
        }

        None
    }

    /// C++ `CvTeam::declareWar`. `war_plan = None` is C++ `NO_WARPLAN`. Not in C++ (docs/RAIDS.md,
    /// section 13): on a raid war between the two it turns the raid war into a war, `t` the
    /// declarer.
    pub fn team_declare_war(&mut self, t: TeamId, other: TeamId, new_diplo: bool, war_plan: Option<WarPlanType>) {
        self.team_declare_war_as(t, other, new_diplo, war_plan, WarKind::War, RaidWarEnd::Declared);
    }

    /// [`Game::team_declare_war`] of kind `kind` (`WarKind::Raid`: a raid war,
    /// [`Game::team_declare_raid`]); its cascade declares in the same kind. A war declared on a
    /// raid war escalates it (`cause`: why, for telemetry); a raid declared on teams at war does
    /// nothing. Team `t`'s declaration (`crate::casus_belli`): its side takes the standing
    /// [`Game::team_declare_war_standing`] gives now, the target's side `Defending`.
    pub(crate) fn team_declare_war_as(&mut self, t: TeamId, other: TeamId, new_diplo: bool, war_plan: Option<WarPlanType>, kind: WarKind, cause: RaidWarEnd) {
        let ctx = self.war_ctx_declared(t, other, kind);
        self.team_declare_war_with(t, other, new_diplo, war_plan, kind, cause, ctx);
    }

    /// A war of conquest between `t` and `other` that nobody chose (`crate::casus_belli`): the
    /// always-war option's, the barbarians' at a game's start. Everything
    /// [`Game::team_declare_war`] does, with no standing on either side.
    pub fn team_declare_war_unattributed(&mut self, t: TeamId, other: TeamId, new_diplo: bool, war_plan: Option<WarPlanType>) {
        self.team_declare_war_with(t, other, new_diplo, war_plan, WarKind::War, RaidWarEnd::Declared, WarCtx::UNATTRIBUTED);
    }

    /// [`Game::team_declare_war_as`] in the context `ctx` (`crate::casus_belli::WarCtx`: the
    /// standings and casus belli of the root declaration's sides, from `t`'s side).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn team_declare_war_with(&mut self, t: TeamId, other: TeamId, new_diplo: bool, war_plan: Option<WarPlanType>, kind: WarKind, cause: RaidWarEnd, ctx: WarCtx) {
        debug_assert!(other != t, "eTeam is not expected to be equal with getID()");
        let raid = kind == WarKind::Raid;
        // A team is never at war with itself: its units would take its own cities (a unit trained
        // in one took it from under `city_pop_order`).
        if other == t {
            return;
        }

        // Not in C++: no declaration (nor cascade) reaches a crusade Host (docs/CRUSADE.md).
        if self.team_is_crusade_host(t) || self.team_is_crusade_host(other) {
            return;
        }

        // Card: Judgment of Junil (docs/CARDS.md): nothing starts a war between two teams under
        // truce, a declaration other wars drag in (defensive pacts, vassals) included.
        if self.team_has_truce(t, other) {
            return;
        }

        // Not in C++: vassals are permanent (docs/VASSALS.md), so nothing starts a war between a
        // vassal and its master (a war would end the vassal deal), a forced declaration (an
        // event, a card, a vote) included. The ordinary gate already refuses it
        // (`team_war_peace_refusal`).
        if self.teams[t].vassal[other] || self.teams[other].vassal[t] {
            return;
        }

        // docs/RAIDS.md, section 13: a war declared on a raid war turns it into a war.
        if self.teams[t].at_war[other] && !raid && self.team_in_raid_war(t, other) {
            self.team_escalate_raid_war(t, other, new_diplo, war_plan, cause, ctx);
            return;
        }

        if !self.teams[t].at_war[other] {
            if self.telemetry.on() {
                if raid {
                    self.tel_declare_raid_war(t, other);
                } else {
                    self.tel_declare_war(t, other, war_plan, self.war_ctx_standing(t, other, ctx));
                }
            }
            //FfH: Added by Kael 11/29/2007
            for p in self.player_ids() {
                if self.players[p].team == t {
                    self.players[p].declaring_war = true;
                }
            }
            //FfH: End Add

            for d in self.deals.ids() {
                // C++ nextDeal never visits a deal deleted meanwhile (killing a deal can end the
                // two teams' other deals of the same kind).
                if !self.deals.contains(d) {
                    continue;
                }

                let first_team = self.players[self.deals[d].first_player].team;
                let second_team = self.players[self.deals[d].second_player].team;
                if (first_team == t && second_team == other) || (first_team == other && second_team == t) {
                    self.deal_kill(d, true);
                }
            }

            for p in self.player_ids() {
                if self.players[p].team == t || self.players[p].team == other {
                    self.player_update_plunder(p, -1, false);
                }
            }

            self.teams[t].at_war[other] = true;
            self.teams[other].at_war[t] = true;
            if raid {
                self.team_set_raid_side(t, other, RaidSide::Raider);
                self.team_set_raid_war_casus_belli(t, other, ctx);
            } else {
                self.team_set_war_of_conquest(t, other, ctx);
            }

            // This game's trade (docs/TRADE.md, 3.4): seizure, and the routes of both sides
            // checked (before units are bumped from the land they may no longer stand on).
            self.routes_on_war(t, other);

            for p in self.player_ids() {
                if self.players[p].team == t || self.players[p].team == other {
                    self.player_update_plunder(p, 1, false);
                }
            }

            self.team_meet(t, other, false);

            self.teams[t].ai_at_peace_counter[other] = 0;
            self.teams[other].ai_at_peace_counter[t] = 0;

            self.teams[t].ai_share_war_counter[other] = 0;
            self.teams[other].ai_share_war_counter[t] = 0;

            let attacked_plan = if self.team_is_barbarian(t) || self.team_is_minor_civ(t) {
                WarPlanType::WARPLAN_ATTACKED
            } else {
                WarPlanType::WARPLAN_ATTACKED_RECENT
            };
            self.team_ai_set_war_plan(other, t, Some(attacked_plan), true);

            for o in self.team_ids() {
                if self.team_is_alive(o) && !self.teams[other].at_war[o] && self.team_ai_is_chosen_war(other, o) {
                    self.team_ai_set_war_plan(other, o, None, true);
                }
            }

            if war_plan.is_some() {
                self.team_ai_set_war_plan(t, other, war_plan, true);
            }

            // C++ FAssert(!AI_isSneakAttackPreparing(eTeam)) (debug check only; handled below).
            if self.teams[t].ai_war_plan[other].is_none() || self.team_ai_is_sneak_attack_preparing(t, other) {
                if self.team_is_human(t) {
                    self.team_ai_set_war_plan(t, other, Some(WarPlanType::WARPLAN_TOTAL), true);
                } else if self.team_is_minor_civ(t) || self.team_is_barbarian(t) || (self.team_get_at_war_count(other, true) == 1) {
                    self.team_ai_set_war_plan(t, other, Some(WarPlanType::WARPLAN_LIMITED), true);
                } else {
                    self.team_ai_set_war_plan(t, other, Some(WarPlanType::WARPLAN_DOGPILE), true);
                }
            }

            self.map_verify_unit_valid_plot();

            for p in self.player_ids() {
                if self.players[p].team == t {
                    self.player_verify_unit_stacks_valid(p);
                }
            }

            game_ai_make_assign_work_dirty(self);

            // UI: Score / CityInfo dirty bits for the active team.

            for i in self.player_ids() {
                if self.players[i].alive {
                    for j in self.player_ids() {
                        if self.players[j].alive && (self.players[i].team == t) && (self.players[j].team == other) {
                            // AI_setFirstContact (AI bookkeeping)
                            self.players[i].ai_first_contact[j] = true;
                            self.players[j].ai_first_contact[i] = true;
                        }
                    }
                }
            }

            self.team_declare_war_memory(t, other);

            for p in self.player_ids() {
                if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                    self.player_update_war_effects(p);
                }
            }

            for p in self.player_ids() {
                if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                    self.player_update_plot_groups(p);
                }
            }

            // C++ `isFinalInitialized() && !GetWorldBuilderMode()` (no world builder here).
            if self.final_initialized {
                // With bNewDiplo, a non-human declaring team opens the AI_DIPLOCOMMENT_DECLARE_WAR
                // diplomacy screen with every human member of `other` its leader can contact
                // (UI only: the game log's diplomacy entries).
                if new_diplo && self.log.enabled && !self.team_is_human(t) {
                    self.log_diplo_with_humans(t, other, "AI_DIPLOCOMMENT_DECLARE_WAR");
                }

                // TXT_KEY_MISC_YOU_DECLARED_WAR_ON / DECLARED_WAR_ON_YOU / SOMEONE_DECLARED_WAR messages
                // and the replay message, between non-barbarian, non-minor teams only.
                if self.log.enabled
                    && !self.team_is_barbarian(t)
                    && !self.team_is_barbarian(other)
                    && !self.team_is_minor_civ(t)
                    && !self.team_is_minor_civ(other)
                {
                    let turn = self.game_turn();
                    let to = self.audience_met_both(t, other);
                    if raid {
                        let (a, b) = (self.raid_war_team_name(t), self.raid_war_team_name(other));
                        self.log.msg_to(turn, to, || format!("The {a} declared a raid war on the {b}."));
                    } else {
                        let (a, b) = (self.team_label(t), self.team_label(other));
                        self.log.msg_to(turn, to, || format!("The {a} declared war on the {b}."));
                    }
                }
            }

            // (`crate::casus_belli`: the root declarer's only, without a casus belli)
            if ctx.cancel_own {
                self.team_declare_war_kill_pact_deals(t, other);
            }

            self.ev_change_war(true, t, other);

            self.team_declare_war_cascade(t, other, new_diplo, kind, cause, ctx);

            //FfH: Added by Kael 11/29/2007
            for p in self.player_ids() {
                if self.players[p].team == t {
                    self.players[p].declaring_war = false;
                }
            }
            //FfH: End Add
        }
    }

    /// `CvTeam::declareWar`'s memory entries: every player of `other` remembers that each player
    /// of `t` declared war on it; every other player whose team likes `other` (Pleased or better)
    /// and is not at war with it remembers a war declared on a friend.
    fn team_declare_war_memory(&mut self, t: TeamId, other: TeamId) {
        for i in self.player_ids() {
            if self.players[i].alive {
                for j in self.player_ids() {
                    if self.players[j].alive && self.players[i].team == t {
                        let j_team = self.players[j].team;
                        if j_team == other {
                            // AI_changeMemoryCount (AI bookkeeping)
                            self.players[j].ai_memory_count[i][MemoryType::MEMORY_DECLARED_WAR] += 1;
                        } else if j_team != t {
                            if self.teams[j_team].has_met[other]
                                && (self.team_ai_get_attitude(j_team, other, true) >= AttitudeType::ATTITUDE_PLEASED) && !self.teams[j_team].at_war[other]
                            {
                                self.players[j].ai_memory_count[i][MemoryType::MEMORY_DECLARED_WAR_ON_FRIEND] += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    /// `CvTeam::declareWar`: the declarer's defensive-pact deals end (unless the target is a
    /// minor civilization).
    fn team_declare_war_kill_pact_deals(&mut self, t: TeamId, other: TeamId) {
        if !self.team_is_minor_civ(other) {
            for i in self.player_ids() {
                if self.players[i].alive && self.players[i].team == t {
                    for d in self.deals.ids() {
                        if !self.deals.contains(d) {
                            continue;
                        }

                        let mut cancel_deal = false;

                        let deal = &self.deals[d];
                        if (deal.first_player == i) || (deal.second_player == i) {
                            if has_trade_item(&deal.first_trades, &[TradeableItem::TRADE_DEFENSIVE_PACT]) {
                                cancel_deal = true;
                            }

                            if has_trade_item(&deal.second_trades, &[TradeableItem::TRADE_DEFENSIVE_PACT]) {
                                cancel_deal = true;
                            }
                        }

                        if cancel_deal {
                            self.deal_kill(d, true);
                        }
                    }
                }
            }
        }
    }

    /// `CvTeam::declareWar`'s cascade, in the declaration's kind, changed by casus belli
    /// (`crate::casus_belli`): the root declarer's pacts cancelled and the root target's pact
    /// partners declaring on the declarer, both only without a casus belli (`ctx.cancel_own`,
    /// `ctx.pacts`); then the target's vassals and masters declared on and the declarer's vassals
    /// and masters declaring on the target, in declarations that bring in no pact partner and
    /// cancel no pact (`WarCtx::nested`). A war no longer ends the target's pacts. A war reaching
    /// a pair in a raid war escalates it; a raid reaching a pair at war does nothing. `ctx` is
    /// from `t`'s side; the pact partners of `other` declare on `t` from the other side
    /// (`WarCtx::flipped`), so each team keeps its side of the root declaration.
    fn team_declare_war_cascade(&mut self, t: TeamId, other: TeamId, new_diplo: bool, kind: WarKind, cause: RaidWarEnd, ctx: WarCtx) {
        if ctx.cancel_own {
            self.team_cancel_defensive_pacts(t);
        }
        let nested = ctx.nested();

        if ctx.pacts {
            for o in self.team_ids() {
                // (`o != t`: a pact flag no deal records survives the cancelling above and would
                // have `t` declare war on itself)
                if o != t && self.team_is_alive(o) && self.teams[o].defensive_pact[other] {
                    self.team_declare_war_with(o, t, new_diplo, Some(WarPlanType::WARPLAN_DOGPILE), kind, cause, nested.flipped());
                }
            }
        }

        for o in self.team_ids() {
            if o != t && o != other && self.team_is_alive(o) {
                if self.teams[o].vassal[other] || self.teams[other].vassal[o] {
                    let plan = self.teams[t].ai_war_plan[other];
                    self.team_declare_war_with(t, o, new_diplo, plan, kind, cause, nested);
                } else if self.teams[o].vassal[t] || self.teams[t].vassal[o] {
                    self.team_declare_war_with(o, other, new_diplo, Some(WarPlanType::WARPLAN_DOGPILE), kind, cause, nested);
                }
            }
        }
    }

    /// Not in C++ (docs/RAIDS.md, section 13): the raid war between `t` and `other` becomes a war
    /// declared by `t`. The flags clear for the pair, and what a declaration does that still
    /// applies runs: the declarer's memory entries, its war plan, its pact deals ended and pacts
    /// cancelled, and the cascade (the target's pact partners and both sides' vassals and masters
    /// brought to war: a pair of the cascade in a raid war escalates, one at peace is declared
    /// on). Deals, routes, plunder and units were settled when the raid war was declared. `ctx`:
    /// the standings the war of conquest gives, from `t`'s side (`crate::casus_belli`).
    pub(crate) fn team_escalate_raid_war(&mut self, t: TeamId, other: TeamId, new_diplo: bool, war_plan: Option<WarPlanType>, cause: RaidWarEnd, ctx: WarCtx) {
        if self.telemetry.on() {
            self.tel_raid_war_end(t, other, cause);
            self.tel_declare_war(t, other, war_plan, self.war_ctx_standing(t, other, ctx));
        }
        for p in self.player_ids() {
            if self.players[p].team == t {
                self.players[p].declaring_war = true;
            }
        }
        self.team_set_raid_side(t, other, RaidSide::None);
        self.team_set_war_of_conquest(t, other, ctx);

        if war_plan.is_some() {
            self.team_ai_set_war_plan(t, other, war_plan, true);
        }

        self.team_declare_war_memory(t, other);

        for p in self.player_ids() {
            if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                self.player_update_war_effects(p);
            }
        }
        for p in self.player_ids() {
            if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                self.player_update_plot_groups(p);
            }
        }
        game_ai_make_assign_work_dirty(self);

        if self.final_initialized && self.log.enabled && !self.team_is_barbarian(t) && !self.team_is_barbarian(other) {
            let turn = self.game_turn();
            let to = self.audience_met_both(t, other);
            let (a, b) = (self.raid_war_team_name(t), self.raid_war_team_name(other));
            self.log.msg_to(turn, to, || format!("The {a} turned their raid war on the {b} into a war."));
        }

        if ctx.cancel_own {
            self.team_declare_war_kill_pact_deals(t, other);
        }

        self.team_declare_war_cascade(t, other, new_diplo, WarKind::War, cause, ctx);

        for p in self.player_ids() {
            if self.players[p].team == t {
                self.players[p].declaring_war = false;
            }
        }
    }


    /// The teams `t` would be at war with after `team_declare_war(t, other)`, without declaring:
    /// its wars now and every team the declaration brings in, followed through the cascade as
    /// [`Game::team_declare_war`] runs it: `other`'s defensive-pact partners declaring on `t`
    /// (only when `t` holds no live casus belli against `other`, [`Game::team_pacts_answer`], for
    /// a raid war too; no other team's partners: `crate::casus_belli`), the target's masters and
    /// vassals declared on, the declarer's masters and vassals declaring on the target, each
    /// recursively. So `other`'s vassals and master, its pact partners and their vassals and
    /// master count. A pair in a raid war escalates and its cascade runs on (docs/RAIDS.md,
    /// section 13). A declare-war preview's enemies (engagements: `WarTest::DeclareWar`).
    pub fn team_wars_after_declaring(&self, t: TeamId, other: TeamId) -> IdxVec<TeamId, bool> {
        type Matrix = IdxVec<TeamId, IdxVec<TeamId, bool>>;
        fn declare(g: &Game, war: &mut Matrix, raid: &mut Matrix, pact: &Matrix, t: TeamId, other: TeamId, pacts: bool) {
            // Card: Judgment of Junil (docs/CARDS.md): a truce stops the declaration.
            if t == other || (war[t][other] && !raid[t][other]) || g.team_has_truce(t, other) {
                return;
            }
            war[t][other] = true;
            war[other][t] = true;
            raid[t][other] = false;
            raid[other][t] = false;
            if pacts {
                for o in g.team_ids() {
                    if o != t && g.team_is_alive(o) && pact[o][other] {
                        declare(g, war, raid, pact, o, t, false);
                    }
                }
            }
            for o in g.team_ids() {
                if o != t && o != other && g.team_is_alive(o) {
                    let (ko, kt, kother) = (&g.teams[o], &g.teams[t], &g.teams[other]);
                    if ko.vassal[other] || kother.vassal[o] {
                        declare(g, war, raid, pact, t, o, false);
                    } else if ko.vassal[t] || kt.vassal[o] {
                        declare(g, war, raid, pact, o, other, false);
                    }
                }
            }
        }
        let n = self.teams.len();
        let mut war: Matrix = IdxVec::from_fn(n, |k| self.teams[k].at_war.clone());
        let mut raid: Matrix = IdxVec::from_fn(n, |k| IdxVec::from_fn(n, |o| self.team_in_raid_war(k, o)));
        let pact: Matrix = IdxVec::from_fn(n, |k| self.teams[k].defensive_pact.clone());
        let pacts = self.team_is_barbarian(t) || self.team_is_barbarian(other) || self.team_pacts_answer(t, other);
        declare(self, &mut war, &mut raid, &pact, t, other, pacts);
        war[t].clone()
    }

    /// C++ `CvTeam::makePeace` (default `bBumpUnits = true`). Not in C++: it ends a raid war
    /// too, and clears its state (docs/RAIDS.md, section 13).
    pub fn team_make_peace(&mut self, t: TeamId, other: TeamId, bump_units: bool) {
        self.team_make_peace_as(t, other, bump_units, RaidWarEnd::Peace);
    }

    /// [`Game::team_make_peace`]; `cause`: how a raid war ends, for telemetry (its vassal cascade
    /// passes it on).
    pub(crate) fn team_make_peace_as(&mut self, t: TeamId, other: TeamId, bump_units: bool, cause: RaidWarEnd) {
        debug_assert!(other != t, "eTeam is not expected to be equal with getID()");

        // Not in C++: a crusade Host never makes peace; its war ends at dissolution.
        for team in [t, other] {
            if let Some(i) = self.crusade_of_host_team(team) {
                if !self.crusades[i].dissolving {
                    return;
                }
            }
            // (A horde's host, crate::horde: while a squad of its is sent against the other.)
            if self.horde_of_host_team(team).is_some_and(|i| self.horde_fights(i, if team == t { other } else { t })) {
                return;
            }
        }

        if self.teams[t].at_war[other] {
            let was_raid = self.team_in_raid_war(t, other);
            if self.telemetry.on() {
                if was_raid {
                    self.tel_raid_war_end(t, other, cause);
                } else {
                    self.tel_make_peace(t, other);
                }
            }
            for p in self.player_ids() {
                if self.players[p].team == t || self.players[p].team == other {
                    self.player_update_plunder(p, -1, false);
                }
            }

            self.teams[t].at_war[other] = false;
            self.teams[other].at_war[t] = false;
            self.team_set_raid_side(t, other, RaidSide::None);
            self.team_casus_belli_on_peace(t, other, was_raid);
            self.capitulation_war_ended(t, other);

            for p in self.player_ids() {
                if self.players[p].team == t || self.players[p].team == other {
                    self.player_update_plunder(p, 1, false);
                }
            }

            self.teams[t].ai_at_war_counter[other] = 0;
            self.teams[other].ai_at_war_counter[t] = 0;

            self.teams[t].ai_war_success[other] = 0;
            self.teams[other].ai_war_success[t] = 0;

            self.team_ai_set_war_plan(t, other, None, true);
            self.team_ai_set_war_plan(other, t, None, true);

            if bump_units {
                self.map_verify_unit_valid_plot();
            }

            game_ai_make_assign_work_dirty(self);

            // UI: Score / CityInfo dirty bits for the active team.

            for p in self.player_ids() {
                if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                    self.player_update_war_effects(p);
                }
            }

            for p in self.player_ids() {
                if self.players[p].alive && ((self.players[p].team == t) || (self.players[p].team == other)) {
                    self.player_update_plot_groups(p);
                }
            }

            // TXT_KEY_MISC_YOU_MADE_PEACE_WITH / SOMEONE_MADE_PEACE messages and the replay message.
            let turn = self.game_turn();
            let to = self.audience_met_both(t, other);
            // (A raid war's quiet end has its own line, with the truce: `team_raid_war_quiet_step`.)
            if was_raid && cause != RaidWarEnd::Quiet {
                let (a, b) = (self.raid_war_team_name(t), self.raid_war_team_name(other));
                self.log.msg_to(turn, to, || format!("The {a} and the {b} ended their raid war."));
            } else if !was_raid {
                let (a, b) = (self.team_label(t), self.team_label(other));
                self.log.msg_to(turn, to, || format!("The {a} and the {b} made peace."));
            }

            self.ev_change_war(false, t, other);

            for o in self.team_ids() {
                if o != t && o != other && self.team_is_alive(o) {
                    if self.teams[o].vassal[other] {
                        self.team_make_peace_as(o, t, bump_units, cause);
                    } else if self.teams[o].vassal[t] {
                        self.team_make_peace_as(o, other, bump_units, cause);
                    }
                }
            }
        }
    }

    /// C++ `CvTeam::getAtWarCount`.
    pub fn team_get_at_war_count(&self, t: TeamId, ignore_minors: bool) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && (!ignore_minors || !self.team_is_minor_civ(o)) && self.teams[t].at_war[o] {
                count += 1;
            }
        }

        count
    }

    /// Whether team `t` is at war with no civilization, a raid war left out.
    pub fn team_at_peace(&self, t: TeamId) -> bool {
        !civ_team_ids(self).any(|o| self.team_at_full_war(t, o) && self.team_is_alive(o) && !self.team_is_minor_civ(o))
    }

    /// C++ `CvTeam::getWarPlanCount`.
    pub fn team_get_war_plan_count(&self, t: TeamId, war_plan: WarPlanType, ignore_minors: bool) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && (!ignore_minors || !self.team_is_minor_civ(o)) && self.teams[t].ai_war_plan[o] == Some(war_plan) {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::getAnyWarPlanCount`.
    pub fn team_get_any_war_plan_count(&self, t: TeamId, ignore_minors: bool) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && (!ignore_minors || !self.team_is_minor_civ(o)) && self.teams[t].ai_war_plan[o].is_some() {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::getChosenWarCount`.
    pub fn team_get_chosen_war_count(&self, t: TeamId, ignore_minors: bool) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && (!ignore_minors || !self.team_is_minor_civ(o)) && self.team_ai_is_chosen_war(t, o) {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::doWarWeariness` (protected; called from `doTurn`).
    pub fn team_do_war_weariness(&mut self, t: TeamId) {
        for o in self.team_ids() {
            if self.teams[t].war_weariness[o] > 0 {
                self.team_change_war_weariness(t, o, 100 * self.d.defines.ww_decay_rate);

                // docs/RAIDS.md, section 13: in a raid war it decays as at peace.
                if !self.team_is_alive(o)
                    || !self.teams[t].at_war[o]
                    || self.team_in_raid_war(t, o)
                    || is_option(self, GameOptionType::GAMEOPTION_ALWAYS_WAR)
                    || is_option(self, GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE)
                {
                    let ww = (self.teams[t].war_weariness[o] * self.d.defines.ww_decay_peace_percent) / 100;
                    self.team_set_war_weariness(t, o, ww);
                }
            }
        }
    }

    /// C++ `CvTeam::setWarWeariness` (clamps at 0).
    pub fn team_set_war_weariness(&mut self, t: TeamId, other: TeamId, value: i32) {
        self.teams[t].war_weariness[other] = value.max(0);
    }

    /// C++ `CvTeam::changeWarWeariness(TeamTypes, int)`.
    ///
    /// Not in C++ (docs/RAIDS.md, section 13): none accrues in a raid war (a positive change is
    /// dropped; the decay is a negative one). Not in C++ (`crate::casus_belli`): a positive change
    /// is scaled by [`Game::team_war_weariness_percent`] (a war `t` is `Justified` or `Defending`
    /// in accrues less).
    pub fn team_change_war_weariness(&mut self, t: TeamId, other: TeamId, change: i32) {
        if change > 0 && self.team_in_raid_war(t, other) {
            return;
        }
        let change = if change > 0 { change * self.team_war_weariness_percent(t, other) / 100 } else { change };
        let v = self.teams[t].war_weariness[other] + change;
        self.team_set_war_weariness(t, other, v);
    }

    /// C++ `CvTeam::changeWarWeariness(TeamTypes eOtherTeam, const CvPlot& kPlot, int iFactor)`
    /// (overload: weighted by the plot's culture split).
    pub fn team_change_war_weariness_at_plot(&mut self, t: TeamId, other: TeamId, plot: PlotIdx, factor: i32) {
        let our_culture = self.plot_count_friendly_culture(plot, t);
        let their_culture = self.plot_count_friendly_culture(plot, other);

        let mut ratio = 100;
        if 0 != our_culture + their_culture {
            ratio = (100 * their_culture) / (our_culture + their_culture);
        }

        self.team_change_war_weariness(t, other, ratio * factor);
    }

    // ------------------------------------------------------------------
    // Contact
    // ------------------------------------------------------------------

    /// C++ `CvTeam::canContact`.
    pub fn team_can_contact(&self, t: TeamId, other: TeamId) -> bool {
        for i in self.player_ids() {
            if self.players[i].alive && self.players[i].team == t {
                for j in self.player_ids() {
                    if self.players[j].alive && self.players[j].team == other && self.player_can_contact(i, j) {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// C++ `CvTeam::meet`.
    pub fn team_meet(&mut self, t: TeamId, other: TeamId, new_diplo: bool) {
        if !self.teams[t].has_met[other] {
            self.team_make_has_met(t, other, new_diplo);
            self.team_make_has_met(other, t, new_diplo);
        }
    }

    /// C++ `CvTeam::makeHasMet`.
    pub fn team_make_has_met(&mut self, t: TeamId, other: TeamId, new_diplo: bool) {
        if !self.teams[t].has_met[other] {
            self.teams[t].has_met[other] = true;

            self.team_update_tech_share(t);

            if self.team_is_human(other) {
                for p in self.player_ids() {
                    if self.players[p].alive && self.players[p].team == t && !self.players[p].human {
                        self.player_clear_research_queue(p);
                        self.player_ai_make_production_dirty(p);
                    }
                }
            }

            for o in civ_team_ids(self) {
                if self.team_is_alive(o) && (self.teams[o].vassal[t] || self.teams[t].vassal[o]) {
                    self.team_meet(o, other, new_diplo);
                }
            }

            // UI: Score dirty bit for the active team.

            if self.is_option(GameOptionType::GAMEOPTION_ALWAYS_WAR) {
                if self.team_is_human(t) && t != other {
                    // (a war nobody chose: no standing, `crate::casus_belli`)
                    self.team_declare_war_unattributed(t, other, false, None);
                }
            } else if self.final_initialized && new_diplo && self.log.enabled {
                // A non-human team at peace with `other` opens the AI_DIPLOCOMMENT_FIRST_CONTACT
                // diplomacy screen with every human member of `other` its leader can contact (UI
                // only: the game log's diplomacy entries).
                if !self.team_is_human(t) && !self.at_war(t, other) {
                    self.log_diplo_with_humans(t, other, "AI_DIPLOCOMMENT_FIRST_CONTACT");
                }
            }

            // report event to Python, along with some other key state
            self.ev_first_contact(t, other);
        }
    }

    /// The `gDLL->beginDiplomacy` loops of `CvTeam::declareWar` and `CvTeam::makeHasMet`: `t`'s
    /// leader opens the `comment` diplomacy screen with every alive human member of `other` it
    /// can speak to (a game log diplomacy entry each; presentation only).
    fn log_diplo_with_humans(&mut self, t: TeamId, other: TeamId, comment: &str) {
        let Some(leader) = self.team_get_leader_id(t) else { return };
        let comment = self.d.t::<DiploCommentType>(comment);
        let turn = self.game_turn();
        for p in self.player_ids() {
            if self.players[p].alive && self.players[p].team == other && self.player_can_speak_to(leader, p) && self.players[p].human {
                self.log.diplo(turn, leader, p, comment);
            }
        }
    }

    /// C++ `CvTeam::getHasMetCivCount`.
    pub fn team_get_has_met_civ_count(&self, t: TeamId, ignore_minors: bool) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && o != t && (!ignore_minors || !self.team_is_minor_civ(o)) && self.teams[t].has_met[o] {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::hasMetHuman`.
    pub fn team_has_met_human(&self, t: TeamId) -> bool {
        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && o != t && self.team_is_human(o) && self.teams[t].has_met[o] {
                return true;
            }
        }

        false
    }

    // ------------------------------------------------------------------
    // Open borders, defensive pacts, force peace
    // ------------------------------------------------------------------

    /// C++ `CvTeam::signOpenBorders`.
    pub fn team_sign_open_borders(&mut self, t: TeamId, other: TeamId) {
        self.team_sign_dual_item(t, other, TradeableItem::TRADE_OPEN_BORDERS);
    }

    /// C++ `CvTeam::signDefensivePact`.
    pub fn team_sign_defensive_pact(&mut self, t: TeamId, other: TeamId) {
        self.team_sign_dual_item(t, other, TradeableItem::TRADE_DEFENSIVE_PACT);
    }

    /// The common body of C++ `CvTeam::signOpenBorders` / `signDefensivePact`: when at peace
    /// and both leaders can trade the item, implement the dual deal between the leaders.
    fn team_sign_dual_item(&mut self, t: TeamId, other: TeamId, item_type: TradeableItem) {
        debug_assert!(other != t);

        if !self.teams[t].at_war[other] && (t != other) {
            let item = set_trade_item(item_type, 0);

            let leader = leader_of(self, t);
            let other_leader = leader_of(self, other);

            if self.player_can_trade_item(leader, other_leader, &item, false) && self.player_can_trade_item(other_leader, leader, &item, false) {
                let our_list = vec![item.clone()];
                let their_list = vec![item];

                self.implement_deal(leader, other_leader, &our_list, &their_list, false);
            }
        }
    }

    /// C++ `CvTeam::canSignDefensivePact` (non-const in C++, read-only).
    pub fn team_can_sign_defensive_pact(&self, t: TeamId, other: TeamId) -> bool {
        for o in civ_team_ids(self) {
            if o != t && o != other {
                let k = &self.teams[o];
                if k.permanent_war_peace[other] != k.permanent_war_peace[t] {
                    return false;
                }

                if self.teams[t].permanent_war_peace[o] != self.teams[other].permanent_war_peace[o] {
                    return false;
                }
            }
        }

        true
    }

    /// C++ `CvTeam::getDefensivePactCount` (`other = None` is C++ `NO_TEAM`: count all).
    pub fn team_get_defensive_pact_count(&self, t: TeamId, other: Option<TeamId>) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && o != t && self.teams[t].defensive_pact[o] && other.map_or(true, |e| self.teams[e].has_met[o]) {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::isFreeTrade`.
    pub fn team_is_free_trade(&self, t: TeamId, other: TeamId) -> bool {
        if self.teams[t].at_war[other] {
            return false;
        }

        if !self.teams[t].has_met[other] {
            return false;
        }

        self.team_is_open_borders(t, other) || self.is_free_trade()
    }

    /// C++ `CvTeam::isOpenBorders`.
    pub fn team_is_open_borders(&self, t: TeamId, other: TeamId) -> bool {
        self.teams[t].open_borders[other]
    }

    /// C++ `CvTeam::setOpenBorders`.
    pub fn team_set_open_borders(&mut self, t: TeamId, other: TeamId, value: bool) {
        if self.team_is_open_borders(t, other) != value {
            self.teams[t].open_borders[other] = value;

            // AI_setOpenBordersCounter (AI bookkeeping)
            self.teams[t].ai_open_borders_counter[other] = 0;

            self.map_verify_unit_valid_plot();

            // One diplomatic blob (docs/VASSALS.md, section 6): open borders with a master apply
            // to its vassals too.
            for o in self.team_ids() {
                if o != t && o != other && self.team_is_alive(o) {
                    if self.teams[o].vassal[t] {
                        self.team_set_open_borders(o, other, value);
                    }
                    if self.teams[o].vassal[other] {
                        self.team_set_open_borders(t, o, value);
                    }
                }
            }

            // UI: Score dirty bit for the active team.

            // (Trade, docs/TRADE.md 3.4: a route this closes closes at its owner's next turn start.)
        }
    }

    /// C++ `CvTeam::setDefensivePact`.
    pub fn team_set_defensive_pact(&mut self, t: TeamId, other: TeamId, value: bool) {
        if self.teams[t].defensive_pact[other] != value {
            self.teams[t].defensive_pact[other] = value;

            // UI: Score_DIRTY_BIT for the active team.
            // UI: when signing (value && !GET_TEAM(other).isDefensivePact(t)): replay message and
            // addMessage TXT_KEY_MISC_PLAYERS_SIGN_DEFENSIVE_PACT to players who met both teams.
        }
    }

    /// C++ `CvTeam::setForcePeace`.
    pub fn team_set_force_peace(&mut self, t: TeamId, other: TeamId, value: bool) {
        self.teams[t].force_peace[other] = value;

        if self.teams[t].force_peace[other] {
            if self.team_ai_is_sneak_attack_preparing(t, other) {
                self.team_ai_set_war_plan(t, other, None, true);
            }

            for o in self.team_ids() {
                if self.teams[o].vassal[other] && self.team_ai_is_sneak_attack_preparing(t, o) {
                    self.team_ai_set_war_plan(t, o, None, true);
                }
            }
        }
    }

    /// C++ `CvTeam::cancelDefensivePacts` (protected).
    pub fn team_cancel_defensive_pacts(&mut self, t: TeamId) {
        for d in self.deals.ids() {
            // C++ nextDeal never visits a deal deleted meanwhile (killing a deal ends the
            // teams' other defensive pact deals).
            if !self.deals.contains(d) {
                continue;
            }

            let mut cancel_deal = false;

            let deal = &self.deals[d];
            if (self.players[deal.first_player].team == t) || (self.players[deal.second_player].team == t) {
                if has_trade_item(&deal.first_trades, &[TradeableItem::TRADE_DEFENSIVE_PACT]) {
                    cancel_deal = true;
                }

                if !cancel_deal && has_trade_item(&deal.second_trades, &[TradeableItem::TRADE_DEFENSIVE_PACT]) {
                    cancel_deal = true;
                }
            }

            if cancel_deal {
                self.deal_kill(d, true);
            }
        }
    }

    /// C++ `CvTeam::isFriendlyTerritory` (`other = None` is C++ `NO_TEAM`).
    pub fn team_is_friendly_territory(&self, t: TeamId, other: Option<TeamId>) -> bool {
        let Some(other) = other else {
            return false;
        };

        if other == t {
            return true;
        }

        if self.teams[other].vassal[t] {
            return true;
        }

        if self.teams[t].vassal[other] && self.team_is_open_borders(t, other) {
            return true;
        }

        false
    }

    // ------------------------------------------------------------------
    // Vassals
    // ------------------------------------------------------------------

    /// C++ `CvTeam::getVassalCount` (`other = None` is C++ `NO_TEAM`: count all).
    pub fn team_get_vassal_count(&self, t: TeamId, other: Option<TeamId>) -> i32 {
        let mut count = 0;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && o != t && self.teams[o].vassal[t] && other.map_or(true, |e| self.teams[e].has_met[o]) {
                count += 1;
            }
        }

        count
    }

    /// C++ `CvTeam::isAVassal`.
    pub fn team_is_a_vassal(&self, t: TeamId) -> bool {
        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && o != t && self.teams[t].vassal[o] {
                return true;
            }
        }

        false
    }

    /// C++ `CvTeam::setVassal(eIndex, bNewValue, bCapitulated)`: make `t` a vassal of
    /// `master` (or free it).
    pub fn team_set_vassal(&mut self, t: TeamId, master: TeamId, value: bool, capitulated: bool) {
        debug_assert!(!value || !self.team_is_a_vassal(master), "can't become a vassal of a vassal");

        if self.teams[t].vassal[master] != value {
            for p in self.player_ids() {
                if self.players[p].team == t {
                    self.player_update_city_sight(p, false, false);
                }
            }

            change_master_outside_units(self, master, -1);

            if self.telemetry.on() {
                self.tel_vassal(t, master, value, capitulated);
            }
            self.teams[t].vassal[master] = value;
            // Score v2 moves half of a vassal's people and land to its master (docs/SCORE.md).
            self.score_dirty = true;

            change_master_outside_units(self, master, 1);

            for p in self.player_ids() {
                if self.players[p].team == t {
                    self.player_update_city_sight(p, true, false);
                }
            }

            for p in self.map.plot_ids() {
                let plot_team = self.plot_get_team(p);
                if (plot_team == Some(t)) || (plot_team == Some(master)) {
                    self.plot_update_culture(p, true, false);
                }
            }

            self.update_plot_groups();

            if self.teams[t].vassal[master] {
                self.teams[t].capitulated = capitulated;
                self.teams[t].dominion.0 = false; // (`team_make_dominion`)
                self.teams[t].vassal_mandate = crate::vassals::VassalMandate::Steady;
                self.teams[t].vassal_war_offense = true;
                self.teams[t].vassal_raid_offense = false;
                self.teams[t].vassal_waypoint = crate::vassals::VassalWaypoint::None;

                // Vassals are always AI-controlled (docs/VASSALS.md, section 6).
                for p in self.player_ids() {
                    if self.players[p].team == t && self.players[p].human {
                        self.players[p].human = false;
                        self.setup.players[p.idx()].human = false;
                    }
                }

                // One diplomatic blob: cancel all existing deals between `t` and third parties
                // (keeping deals with `master`, e.g., the vassal deal itself).
                for d in self.deals.ids() {
                    if !self.deals.contains(d) {
                        continue;
                    }
                    let deal = &self.deals[d];
                    let t1 = self.players[deal.first_player].team;
                    let t2 = self.players[deal.second_player].team;
                    if t1 == t || t2 == t {
                        let other_team = if t1 == t { t2 } else { t1 };
                        if other_team != master && other_team != t {
                            self.deal_kill(d, true);
                        } else {
                            let ended = [TradeableItem::TRADE_DEFENSIVE_PACT, TradeableItem::TRADE_PEACE_TREATY];
                            if has_trade_item(&deal.first_trades, &ended) || has_trade_item(&deal.second_trades, &ended) {
                                self.deal_kill(d, true);
                            }
                        }
                    }
                }

                self.team_set_force_peace(t, master, false);
                self.team_set_force_peace(master, t, false);

                // Declare war on teams you should be at war with
                for o in self.team_ids() {
                    if (o != t) && (o != master) && self.team_is_alive(o) {
                        if self.teams[master].has_met[o] {
                            self.team_meet(t, o, true);
                        }

                        if self.teams[t].has_met[o] {
                            self.team_meet(master, o, true);
                        }

                        // docs/RAIDS.md, section 13: in the master's kind of war; where the two
                        // are at war with `o` in different kinds, the raid war becomes a war (a
                        // vassal and its master are always in the same kind of war).
                        // `crate::casus_belli`: a joined war, the joiner on its principal's side
                        // (default).
                        let (kind_m, kind_t) = (self.team_war_kind(master, o), self.team_war_kind(t, o));
                        let dogpile = Some(WarPlanType::WARPLAN_DOGPILE);
                        if self.teams[master].at_war[o] {
                            if kind_m == WarKind::Raid && kind_t == WarKind::War {
                                let ctx = self.war_ctx_joined(t, o);
                                self.team_declare_war_with(master, o, false, dogpile, WarKind::War, RaidWarEnd::Declared, ctx);
                            } else {
                                let ctx = self.war_ctx_joined(master, o);
                                self.team_declare_war_with(t, o, false, dogpile, kind_m, RaidWarEnd::Declared, ctx);
                            }
                        } else if self.teams[t].at_war[o] {
                            if capitulated {
                                self.team_make_peace(t, o, true);
                            } else {
                                let ctx = self.war_ctx_joined(t, o);
                                self.team_declare_war_with(master, o, false, dogpile, kind_t, RaidWarEnd::Declared, ctx);
                            }
                        }
                    }
                }

                for o in self.team_ids() {
                    if self.team_is_alive(o) {
                        if !self.teams[o].at_war[t] {
                            self.team_ai_set_war_plan(o, t, None, true);
                            self.team_ai_set_war_plan(t, o, None, true);
                        }

                        if !self.teams[o].at_war[master] {
                            self.team_ai_set_war_plan(o, master, None, true);
                        }
                    }
                }

                // Sync open borders with the master's bloc and every living third team once war/peace
                // and meeting states have settled.
                self.team_set_open_borders(t, master, true);
                self.team_set_open_borders(master, t, true);
                for o in self.team_ids() {
                    if o != t && o != master && self.team_is_alive(o) {
                        let m_to_o = self.teams[master].open_borders[o];
                        let o_to_m = self.teams[o].open_borders[master];
                        self.team_set_open_borders(t, o, m_to_o);
                        self.team_set_open_borders(o, t, o_to_m);
                    }
                }

                // All our vassals now become free
                for o in self.team_ids() {
                    if (o != t) && (o != master) && self.team_is_alive(o) && self.teams[o].vassal[t] {
                        self.team_free_vassal(t, o);
                    }
                }

                // C++ `isFinalInitialized() && !GetWorldBuilderMode()` (no world builder here).
                if self.final_initialized {
                    // TXT_KEY_MISC_CAPITULATE_AGREEMENT / TXT_KEY_MISC_VASSAL_AGREEMENT replay message,
                    // also sent to every alive player who has met both teams.
                    let kind = if capitulated { "capitulated to" } else { "became a vassal of" };
                    let (a, b) = (self.team_label(t), self.team_label(master));
                    let turn = self.game_turn();
                    let to = self.audience_met_both(t, master);
                    self.log.msg_to(turn, to, || format!("The {a} {kind} the {b}."));
                }
            } else {
                // No vassal revolts in this game (docs/VASSALS.md): a living vassal is freed only
                // when its master itself becomes a vassal (above, "All our vassals now become
                // free"). C++ sent TXT_KEY_MISC_SURRENDER_REVOLT / TXT_KEY_MISC_VASSAL_REVOLT here.
                if self.final_initialized && self.team_is_alive(t) && self.team_is_alive(master) {
                    let turn = self.game_turn();
                    let to = self.audience_met_both(t, master);
                    let (a, b) = (self.team_label(t), self.team_label(master));
                    self.log.msg_to(turn, to, || format!("The {a} are no longer a vassal of the {b}."));
                }

                self.teams[t].capitulated = false;
                // A Dominion set free keeps the techs, and researches for itself from now on.
                self.teams[t].dominion.0 = false;
                self.teams[t].vassal_mandate = crate::vassals::VassalMandate::Steady;
                self.teams[t].vassal_war_offense = true;
                self.teams[t].vassal_raid_offense = false;
                self.teams[t].vassal_waypoint = crate::vassals::VassalWaypoint::None;
            }

            self.vassals_sync_resources();
            self.vassals_clean_waypoints();

            // (C++ refreshed the master's maintenance here: its vassals' cities counted in it. They
            // cost nothing in this game, so vassalage leaves maintenance unchanged.)

            if self.final_initialized {
                self.ev_vassal_state(master, t, value);
            }
        }
    }

    /// C++ `CvTeam::assignVassal` (`const` in C++ but mutates other teams and deals).
    pub fn team_assign_vassal(&mut self, t: TeamId, vassal: TeamId, surrender: bool) {
        self.team_set_vassal(vassal, t, true, surrender);

        let mut item = set_trade_item(if surrender { TradeableItem::TRADE_SURRENDER } else { TradeableItem::TRADE_VASSAL }, 0);
        item.data = 1;

        for p in self.player_ids() {
            if self.players[p].team == vassal && self.players[p].alive {
                let our_list: Vec<TradeData> = Vec::new();
                let their_list = vec![item.clone()];

                for j in self.player_ids() {
                    if self.players[j].team == t {
                        self.implement_deal(j, p, &our_list, &their_list, true);
                    }
                }
            }
        }
    }

    /// C++ `CvTeam::freeVassal` (`const` in C++ but kills deals).
    pub fn team_free_vassal(&mut self, t: TeamId, vassal: TeamId) {
        let vassal_items = [TradeableItem::TRADE_VASSAL, TradeableItem::TRADE_SURRENDER];

        for d in self.deals.ids() {
            // C++ nextDeal never visits a deal deleted meanwhile.
            if !self.deals.contains(d) {
                continue;
            }

            let mut valid = true;

            let deal = &self.deals[d];
            let first_team = self.players[deal.first_player].team;
            let second_team = self.players[deal.second_player].team;

            if (first_team == vassal) && (second_team == t) && has_trade_item(&deal.first_trades, &vassal_items) {
                valid = false;
            }

            if valid && (first_team == t) && (second_team == vassal) && has_trade_item(&deal.second_trades, &vassal_items) {
                valid = false;
            }

            if !valid {
                self.deal_kill(d, true);
            }
        }
    }

    /// C++ `CvTeam::isParent`.
    pub fn team_is_parent(&self, t: TeamId, other: TeamId) -> bool {
        if self.teams[other].vassal[t] {
            for p in self.player_ids() {
                if self.players[p].alive && self.players[p].team == other {
                    if let Some(parent) = self.players[p].parent {
                        if self.players[parent].team == t {
                            return true;
                        }
                    }
                }
            }
        }

        false
    }

    // ------------------------------------------------------------------
    // CvTeamAI bookkeeping read/written by rules code
    // ------------------------------------------------------------------

    /// C++ `CvTeamAI::AI_setWarPlan` (C++ default `bWar = true`). `plan = None` is `NO_WARPLAN`.
    pub fn team_ai_set_war_plan(&mut self, t: TeamId, other: TeamId, plan: Option<WarPlanType>, war: bool) {
        if self.teams[t].ai_war_plan[other] != plan && (war || !self.teams[t].at_war[other]) {
            if self.telemetry.on() {
                self.tel_war_plan(t, other, plan);
            }
            self.teams[t].ai_war_plan[other] = plan;

            // AI_setWarPlanStateCounter(eIndex, 0)
            self.teams[t].ai_war_plan_state_counter[other] = 0;

            // AI: AI_updateAreaStragies() (area AI types, AI-only state).
            self.ai_hook_team(t, AiHook::TeamAreaStrategies(t));

            for p in self.player_ids() {
                if self.players[p].alive && self.players[p].team == t && !self.players[p].human {
                    // AI_makeProductionDirty (city bookkeeping flag)
                    self.player_ai_make_production_dirty(p);
                }
            }
        }
    }

    /// C++ `CvTeamAI::AI_isChosenWar`.
    pub fn team_ai_is_chosen_war(&self, t: TeamId, other: TeamId) -> bool {
        match self.teams[t].ai_war_plan[other] {
            Some(WarPlanType::WARPLAN_ATTACKED_RECENT) | Some(WarPlanType::WARPLAN_ATTACKED) => false,
            Some(WarPlanType::WARPLAN_PREPARING_LIMITED)
            | Some(WarPlanType::WARPLAN_PREPARING_TOTAL)
            | Some(WarPlanType::WARPLAN_LIMITED)
            | Some(WarPlanType::WARPLAN_TOTAL)
            | Some(WarPlanType::WARPLAN_DOGPILE) => true,
            _ => false,
        }
    }

    /// C++ `CvTeamAI::AI_isSneakAttackPreparing`.
    pub fn team_ai_is_sneak_attack_preparing(&self, t: TeamId, other: TeamId) -> bool {
        let plan = self.teams[t].ai_war_plan[other];
        plan == Some(WarPlanType::WARPLAN_PREPARING_LIMITED) || plan == Some(WarPlanType::WARPLAN_PREPARING_TOTAL)
    }

    /// C++ `CvTeamAI::AI_isSneakAttackReady`.
    pub fn team_ai_is_sneak_attack_ready(&self, t: TeamId, other: TeamId) -> bool {
        self.team_ai_is_chosen_war(t, other) && !self.team_ai_is_sneak_attack_preparing(t, other)
    }

    /// C++ `CvTeamAI::AI_shareWar`.
    pub fn team_ai_share_war(&self, t: TeamId, other: TeamId) -> bool {
        for o in civ_team_ids(self) {
            if self.team_is_alive(o) && !self.team_is_minor_civ(o) && o != t && o != other && self.teams[t].at_war[o] && self.teams[other].at_war[o] {
                return true;
            }
        }

        false
    }

    /// C++ `CvTeamAI::AI_getAttitude` (team average of the member players' attitudes;
    /// C++ default `bForced = true`). Read by rules (declareWar memory, CvUnit, CvPlayer).
    ///
    /// Same averaging as the C++: over every pair of an alive member `i` of `t` and another
    /// alive player `j` (`i != j`) of `other` or of a team that is `other`'s vassal or master,
    /// the sum of `i`'s attitudes towards `j` as `AttitudeTypes` values (0 = FURIOUS ..
    /// 4 = FRIENDLY), integer-divided by the number of pairs; CAUTIOUS without pairs. The
    /// player attitude (C++ `CvPlayerAI::AI_getAttitude`) is the controller's
    /// (`Controller::attitude`, the new AI's relations).
    /// `forced` applies the C++ `bForced` overrides (`Game::player_ai_get_attitude`).
    pub fn team_ai_get_attitude(&self, t: TeamId, other: TeamId, forced: bool) -> AttitudeType {
        debug_assert!(other != t, "shouldn't call this function on ourselves");

        let mut attitude = 0;
        let mut count = 0;

        for i in self.player_ids() {
            if self.players[i].alive && self.players[i].team == t {
                for j in self.player_ids() {
                    if self.players[j].alive && i != j {
                        let team_loop = self.players[j].team;
                        if team_loop == other || self.teams[team_loop].vassal[other] || self.teams[other].vassal[team_loop] {
                            attitude += self.player_ai_get_attitude(i, j, forced).i();
                            count += 1;
                        }
                    }
                }
            }
        }

        if count > 0 {
            return AttitudeType::from_usize((attitude / count) as usize);
        }

        AttitudeType::ATTITUDE_CAUTIOUS
    }

    /// C++ `CvTeamAI::AI_getAttitudeVal` (C++ default `bForced = true`): the average, over every
    /// pair of an alive member of `t` and an alive member of `other`, of the member's attitude
    /// value towards the other player (0 without pairs). Read by `team_ai_update_worst_enemy`.
    ///
    /// Deliberate deviation: C++ averages `CvPlayerAI::AI_getAttitudeVal`, the raw attitude
    /// score (roughly -100..100, the source of the AttitudeTypes thresholds); the controller only
    /// gives an `AttitudeType`, so its index (0 = FURIOUS .. 4 = FRIENDLY) is the value here.
    /// `forced`: see `team_ai_get_attitude`.
    pub fn team_ai_get_attitude_val(&self, t: TeamId, other: TeamId, forced: bool) -> i32 {
        debug_assert!(other != t, "shouldn't call this function on ourselves");

        let mut attitude_val = 0;
        let mut count = 0;

        for i in self.player_ids() {
            if self.players[i].alive && self.players[i].team == t {
                for j in self.player_ids() {
                    if self.players[j].alive && self.players[j].team == other {
                        attitude_val += self.player_ai_get_attitude(i, j, forced).i();
                        count += 1;
                    }
                }
            }
        }

        if count > 0 {
            return attitude_val / count;
        }

        0
    }

    /// C++ `CvTeamAI::AI_doCounter` (the bookkeeping part of `AI_doTurnPre`, called from
    /// `CvTeam::doTurn`): advances the per-team contact counters read by rules code.
    pub fn team_ai_do_counter(&mut self, t: TeamId) {
        for o in self.team_ids() {
            if self.team_is_alive(o) && o != t {
                // AI_changeWarPlanStateCounter
                self.teams[t].ai_war_plan_state_counter[o] += 1;

                if self.teams[t].at_war[o] {
                    self.teams[t].ai_at_war_counter[o] += 1;
                } else {
                    self.teams[t].ai_at_peace_counter[o] += 1;
                }

                if self.teams[t].has_met[o] {
                    self.teams[t].ai_has_met_counter[o] += 1;
                }

                if self.team_is_open_borders(t, o) {
                    self.teams[t].ai_open_borders_counter[o] += 1;
                }

                if self.teams[t].defensive_pact[o] {
                    self.teams[t].ai_defensive_pact_counter[o] += 1;
                } else if self.teams[t].ai_defensive_pact_counter[o] > 0 {
                    self.teams[t].ai_defensive_pact_counter[o] -= 1;
                }

                if self.teams[t].has_met[o] && self.team_ai_share_war(t, o) {
                    self.teams[t].ai_share_war_counter[o] += 1;
                }
            }
        }
    }

    /// C++ `CvTeamAI::AI_updateWorstEnemy` (called from `CvTeam::addTeam` and the
    /// `AI_doTurnPost` part of `CvTeam::doTurn`; the result is read by CvPlayer events/trades).
    /// Never a crusade's Host, which is no civilization to trade with or befriend.
    pub fn team_ai_update_worst_enemy(&mut self, t: TeamId) {
        let mut best_team = None;
        let mut best_value = MAX_INT;

        for o in civ_team_ids(self) {
            if self.team_is_alive(o)
                && !self.team_is_crusade_host(o)
                && o != t && !self.teams[o].vassal[t] && self.teams[t].has_met[o] && self.team_ai_get_attitude(t, o, true) < AttitudeType::ATTITUDE_CAUTIOUS
            {
                let value = self.team_ai_get_attitude_val(t, o, true);
                if value < best_value {
                    best_value = value;
                    best_team = Some(o);
                }
            }
        }

        self.teams[t].ai_worst_enemy = best_team;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::Controller;
    use crate::deal::Deal;
    use crate::map::{Map, MapInitData};
    use crate::player::Player;
    use crate::setup::GameSetup;
    use std::sync::Arc;

    /// A game whose first `teams.len()` player slots are alive civs on the given teams (the
    /// other slots are reset, dead players on their own teams).
    fn game(teams: &[u8]) -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, teams.len(), "WORLDSIZE_DUEL", 7);
        for (i, &t) in teams.iter().enumerate() {
            setup.players[i].team = TeamId(t);
        }
        let mut g = Game::new(d, setup);
        let (n_players, n_teams) = (g.num_players(), g.num_teams());
        for p in g.player_ids() {
            g.players[p] = Player::new(d, p, &g.setup.players[p.idx()], n_players, n_teams);
        }
        for i in 0..teams.len() {
            let p = PlayerId(i as u8);
            g.players[p].alive = true;
            g.players[p].ever_alive = true;
            let t = g.players[p].team;
            g.teams[t].num_members += 1;
            g.teams[t].alive_count += 1;
            g.teams[t].ever_alive_count += 1;
        }
        g
    }

    fn meet(g: &mut Game, a: TeamId, b: TeamId) {
        g.teams[a].has_met[b] = true;
        g.teams[b].has_met[a] = true;
    }

    /// Player attitudes from a table: `0[p][towards]` is an `AttitudeType` index.
    struct FixedAttitudes(Vec<Vec<u16>>);

    impl Controller for FixedAttitudes {
        fn attitude(&self, _g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
            AttitudeType(self.0[p.idx()][towards.idx()])
        }
    }

    /// Every player gets a `FixedAttitudes` controller; attitudes not in `entries` are CAUTIOUS.
    fn set_attitudes(g: &mut Game, entries: &[(u8, u8, AttitudeType)]) {
        let n = g.num_players();
        let mut table = vec![vec![AttitudeType::ATTITUDE_CAUTIOUS.0; n]; n];
        for &(p, towards, attitude) in entries {
            table[p as usize][towards as usize] = attitude.0;
        }
        let controller: Arc<dyn Controller> = Arc::new(FixedAttitudes(table));
        for p in g.player_ids() {
            g.controllers[p] = controller.clone();
        }
    }

    #[test]
    fn declaring_war_needs_contact_and_no_forced_peace() {
        let mut g = game(&[0, 1, 2]);
        let (a, b, c) = (TeamId(0), TeamId(1), TeamId(2));
        assert!(!g.team_can_declare_war(a, a));
        assert!(!g.team_can_declare_war(a, b), "not met");

        meet(&mut g, a, b);
        assert!(g.team_can_declare_war(a, b));

        g.teams[a].force_peace[b] = true;
        assert!(!g.team_can_declare_war(a, b));
        g.teams[a].force_peace[b] = false;

        // forced peace with the target's master
        g.teams[b].vassal[c] = true;
        g.teams[a].force_peace[c] = true;
        assert!(!g.team_can_declare_war(a, b));
        g.teams[a].force_peace[c] = false;
        assert!(g.team_can_declare_war(a, b), "a vassal can be attacked");
        g.teams[b].vassal[c] = false;

        // a vassal cannot change war and peace itself
        meet(&mut g, c, a);
        g.teams[c].vassal[b] = true;
        assert!(!g.team_can_declare_war(c, a));
        g.teams[c].vassal[b] = false;
        assert!(g.team_can_declare_war(c, a));

        g.teams[a].at_war[b] = true;
        g.teams[b].at_war[a] = true;
        assert!(!g.team_can_declare_war(a, b));
        g.teams[a].at_war[b] = false;
        g.teams[b].at_war[a] = false;

        g.teams[a].permanent_war_peace[b] = true;
        assert!(!g.team_can_declare_war(a, b));
        g.teams[a].permanent_war_peace[b] = false;

        g.setup.options[GameOptionType::GAMEOPTION_ALWAYS_PEACE] = true;
        assert!(!g.team_can_declare_war(a, b));
        g.setup.options[GameOptionType::GAMEOPTION_ALWAYS_PEACE] = false;

        g.teams[b].alive_count = 0;
        assert!(!g.team_can_declare_war(a, b), "dead target");
    }

    #[test]
    fn a_pact_no_deal_records_does_not_turn_a_declaration_on_the_declarer() {
        let mut g = game(&[0, 1]);
        let (a, b) = (TeamId(0), TeamId(1));
        meet(&mut g, a, b);
        // Pact flags with no deal behind them: cancelling the declarer's pacts leaves them.
        g.team_set_defensive_pact(a, b, true);
        g.team_set_defensive_pact(b, a, true);
        g.team_declare_war(a, b, false, None);
        assert!(g.at_war(a, b));
        assert!(!g.teams[a].at_war[a] && !g.teams[b].at_war[b], "no team is at war with itself");
    }

    #[test]
    fn free_trade_needs_contact_peace_and_open_borders() {
        let mut g = game(&[0, 1]);
        let (a, b) = (TeamId(0), TeamId(1));
        g.teams[a].open_borders[b] = true;
        assert!(!g.team_is_free_trade(a, b), "not met");

        meet(&mut g, a, b);
        assert!(g.team_is_free_trade(a, b));
        g.teams[a].open_borders[b] = false;
        assert!(!g.team_is_free_trade(a, b));

        // CvGame free trade (vote effect) instead of open borders
        g.free_trade_count = 1;
        assert!(g.team_is_free_trade(a, b));

        g.teams[a].at_war[b] = true;
        g.teams[b].at_war[a] = true;
        assert!(!g.team_is_free_trade(a, b), "at war");
    }

    #[test]
    fn open_borders_reset_the_counter_and_keep_the_always_open_borders_quirk() {
        let mut g = game(&[0, 1]);
        let (a, b) = (TeamId(0), TeamId(1));
        // (not met: free trade does not change, so no trade route update)
        g.teams[a].ai_open_borders_counter[b] = 7;
        g.team_set_open_borders(a, b, true);
        assert!(g.teams[a].open_borders[b] && g.team_is_open_borders(a, b));
        assert!(!g.teams[b].open_borders[a], "one side only");
        assert_eq!(g.teams[a].ai_open_borders_counter[b], 0);

        g.teams[a].ai_open_borders_counter[b] = 3;
        g.team_set_open_borders(a, b, true);
        assert_eq!(g.teams[a].ai_open_borders_counter[b], 3, "no change, no reset");
    }

    #[test]
    fn war_weariness_at_a_plot_follows_the_culture_split() {
        let mut g = game(&[0, 1]);
        let (a, b) = (TeamId(0), TeamId(1));
        let init = MapInitData { grid_w: 2, grid_h: 2, ..Default::default() };
        g.map = Map::new(g.d, &init, g.num_players(), g.num_teams());
        let plot = PlotIdx(0);

        // nobody's culture: the full factor
        g.team_change_war_weariness_at_plot(a, b, plot, 2);
        assert_eq!(g.teams[a].war_weariness[b], 200);

        g.map.plots[plot].culture[PlayerId(0)] = 30;
        g.map.plots[plot].culture[PlayerId(1)] = 10;
        g.team_change_war_weariness_at_plot(a, b, plot, 2);
        assert_eq!(g.teams[a].war_weariness[b], 200 + (100 * 10 / 40) * 2);
        assert_eq!(g.teams[b].war_weariness[a], 0);
    }

    #[test]
    fn parent_is_the_master_of_a_split_vassal() {
        let mut g = game(&[0, 1]);
        let (a, b) = (TeamId(0), TeamId(1));
        g.players[PlayerId(1)].parent = Some(PlayerId(0));
        assert!(!g.team_is_parent(a, b), "not a vassal");
        g.teams[b].vassal[a] = true;
        assert!(g.team_is_parent(a, b));
        assert!(!g.team_is_parent(b, a));
        g.players[PlayerId(1)].alive = false;
        assert!(!g.team_is_parent(a, b), "dead members do not count");
    }

    #[test]
    fn team_attitude_averages_member_attitudes_including_vassals() {
        // players 0 and 1 on team 0, player 2 on team 2, player 3 on team 3 (vassal of team 2)
        let mut g = game(&[0, 0, 2, 3]);
        let (t0, t2, t3) = (TeamId(0), TeamId(2), TeamId(3));
        g.teams[t3].vassal[t2] = true;
        set_attitudes(
            &mut g,
            &[
                (0, 2, AttitudeType::ATTITUDE_FURIOUS),
                (0, 3, AttitudeType::ATTITUDE_ANNOYED),
                (1, 2, AttitudeType::ATTITUDE_ANNOYED),
                (1, 3, AttitudeType::ATTITUDE_ANNOYED),
                (2, 0, AttitudeType::ATTITUDE_PLEASED),
                (2, 1, AttitudeType::ATTITUDE_FRIENDLY),
            ],
        );

        // pairs (0,2) (0,3) (1,2) (1,3): (0 + 1 + 1 + 1) / 4 = 0 (integer division)
        assert_eq!(g.team_ai_get_attitude(t0, t2, true), AttitudeType::ATTITUDE_FURIOUS);
        // towards the vassal: its master's members count too
        assert_eq!(g.team_ai_get_attitude(t0, t3, true), AttitudeType::ATTITUDE_FURIOUS);
        // (3 + 4) / 2 = 3
        assert_eq!(g.team_ai_get_attitude(t2, t0, true), AttitudeType::ATTITUDE_PLEASED);
        // no member to judge: CAUTIOUS
        assert_eq!(g.team_ai_get_attitude(t0, TeamId(1), true), AttitudeType::ATTITUDE_CAUTIOUS);

        // the attitude value only pairs with the team's own members: (0 + 1) / 2
        assert_eq!(g.team_ai_get_attitude_val(t0, t2, true), 0);
        assert_eq!(g.team_ai_get_attitude_val(t0, t3, true), 1);
        assert_eq!(g.team_ai_get_attitude_val(t0, TeamId(1), true), 0);
    }

    #[test]
    fn worst_enemy_is_the_met_team_we_like_least() {
        let mut g = game(&[0, 1, 2]);
        let (a, b, c) = (TeamId(0), TeamId(1), TeamId(2));
        set_attitudes(&mut g, &[(0, 1, AttitudeType::ATTITUDE_ANNOYED), (0, 2, AttitudeType::ATTITUDE_FURIOUS)]);

        g.team_ai_update_worst_enemy(a);
        assert_eq!(g.teams[a].ai_worst_enemy, None, "nobody met");

        meet(&mut g, a, b);
        meet(&mut g, a, c);
        g.team_ai_update_worst_enemy(a);
        assert_eq!(g.teams[a].ai_worst_enemy, Some(c));

        // our own vassals are never the worst enemy
        g.teams[c].vassal[a] = true;
        g.team_ai_update_worst_enemy(a);
        assert_eq!(g.teams[a].ai_worst_enemy, Some(b));

        // only teams below CAUTIOUS qualify
        set_attitudes(&mut g, &[(0, 2, AttitudeType::ATTITUDE_FURIOUS)]);
        g.team_ai_update_worst_enemy(a);
        assert_eq!(g.teams[a].ai_worst_enemy, None);
    }

    fn add_deal(g: &mut Game, first: u8, second: u8, first_trades: &[TradeableItem], second_trades: &[TradeableItem]) -> DealId {
        let d = g.deals.insert_with(|id| Deal::new(id, PlayerId(first), PlayerId(second)));
        g.deals[d].first_trades = first_trades.iter().map(|&i| set_trade_item(i, 1)).collect();
        g.deals[d].second_trades = second_trades.iter().map(|&i| set_trade_item(i, 1)).collect();
        d
    }

    #[test]
    fn cancelling_defensive_pacts_kills_only_the_pact_deals() {
        let mut g = game(&[0, 1, 2]);
        let (a, b) = (TeamId(0), TeamId(1));
        let dp = [TradeableItem::TRADE_DEFENSIVE_PACT];
        let pact = add_deal(&mut g, 0, 1, &dp, &dp);
        g.teams[a].defensive_pact[b] = true;
        g.teams[b].defensive_pact[a] = true;
        // a pact between two other players' teams survives
        let other_pact = add_deal(&mut g, 1, 2, &dp, &dp);
        // a deal of team `a` without a pact survives
        let pp = [TradeableItem::TRADE_PEACE_TREATY];
        let peace = add_deal(&mut g, 2, 0, &pp, &pp);

        g.team_cancel_defensive_pacts(a);
        assert!(!g.deals.contains(pact));
        assert!(!g.teams[a].defensive_pact[b] && !g.teams[b].defensive_pact[a]);
        assert!(g.deals.contains(other_pact));
        assert!(g.deals.contains(peace));
    }

    #[test]
    fn freeing_a_vassal_kills_the_vassal_deals_it_gives() {
        let mut g = game(&[0, 1, 2]);
        let (a, b) = (TeamId(0), TeamId(1));
        let vassal = [TradeableItem::TRADE_VASSAL];
        let surrender = [TradeableItem::TRADE_SURRENDER];
        // the vassal (team b) gives the vassal item to its master (team a), as either party
        let given_first = add_deal(&mut g, 1, 0, &vassal, &[]);
        let given_second = add_deal(&mut g, 0, 1, &[], &surrender);
        // the master giving such an item, or a vassal item with a third team, is not freed
        let master_gives = add_deal(&mut g, 0, 1, &vassal, &[]);
        let third_team = add_deal(&mut g, 1, 2, &vassal, &[]);

        g.team_free_vassal(a, b);
        assert!(!g.deals.contains(given_first));
        assert!(!g.deals.contains(given_second));
        assert!(g.deals.contains(master_gives));
        assert!(g.deals.contains(third_team));
    }
}
