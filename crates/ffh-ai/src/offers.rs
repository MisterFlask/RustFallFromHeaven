//! Deals the AI offers to human players (C++ `CvPlayerAI::AI_doDiplo`'s contacts with a human:
//! `gDLL->beginDiplomacy` with an offer the human accepts or refuses). The human's controller
//! answers through `Controller::consider_offer` (ffh-play turns it into a modal); an accepted
//! deal is implemented as the AI's own deals are.
//!
//! * **Peace** (`CONTACT_PEACE_TREATY`): at war with a human team for more than 10 turns, when
//!   the AI seeks peace (`diplomacy::seeks_peace`, as with another AI: the war goes badly, drags on,
//!   is quiet, or is won and for sale).
//! * **Resources** (`CONTACT_TRADE_BONUS`): at peace with a human it does not dislike, a resource
//!   of the human's it wants, paid for with a surplus of its own or with gold, at most what the
//!   resource is worth to it and not much less (`trade::payment_to_human`): a deal the AI's own
//!   `consider_offer` would accept. (Technology is in no deal: docs/PORTING.md "Changes from FFH2".)
//!
//! As in C++, only a team leader contacts, only a human team leader is contacted, and a human
//! is contacted at most once per AI turn. C++ waits the leader's contact delay after each
//! contact and then draws `1 / iContactRand` per turn; the AI draws no random numbers and keeps
//! no contact timers (no state outside `Game`), so each pair is contacted on a fixed schedule:
//! every `iContactDelay + iContactRand` turns. AI-only games are untouched (no human).

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_data::*;

use crate::view::View;

fn peace_item() -> TradeData {
    TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false }
}

/// The alive leader player of team `t` (C++ `CvTeam::getLeaderID`).
fn leader(g: &Game, t: TeamId) -> Option<PlayerId> {
    g.player_ids().into_iter().find(|&q| g.players[q].alive && g.players[q].team == t)
}

/// Is this turn the AI `p`'s turn to contact `human` about `contact` (every `iContactDelay +
/// iContactRand` turns, staggered by the two players)?
pub(crate) fn contact_due(g: &Game, p: PlayerId, human: PlayerId, contact: &str) -> bool {
    let Some(c) = g.d.ty::<ContactType>(contact) else { return false };
    let Some(l) = g.players[p].personality_type.map(|l| &g.d.leader_heads[l]) else { return false };
    let period = (l.contact_delay[c] + l.contact_rand[c]).max(1);
    (g.game_turn() + 7 * p.0 as i32 + 3 * human.0 as i32).rem_euclid(period) == 0
}

/// The AI player `v.p` offers its deals to the human players (once per turn, on its first
/// `play_turn` call).
pub fn to_humans(g: &mut Game, v: &View) {
    let p = v.p;
    let team = v.team;
    if v.barbarian || g.players[p].human || g.team_is_human(team) || leader(g, team) != Some(p) {
        return;
    }
    for human in g.player_ids() {
        let hp = &g.players[human];
        if !hp.alive || !hp.human || hp.team == team || leader(g, hp.team) != Some(human) {
            continue;
        }
        let their = hp.team;
        if !g.teams[team].has_met[their] || !crate::diplomacy::can_talk(g, p, human) {
            continue;
        }
        // abContacted: one contact per human a turn, peace first, then a resource offer.
        if g.at_war(team, their) {
            offer_peace(g, p, human);
        } else {
            offer_resource_trade(g, p, human);
        }
    }
}

fn offer_peace(g: &mut Game, p: PlayerId, human: PlayerId) {
    let (team, their) = (g.players[p].team, g.players[human].team);
    if g.teams[team].ai_at_war_counter[their] <= 10 || !contact_due(g, p, human, "CONTACT_PEACE_TREATY") {
        return;
    }
    let plan = crate::victory::plan(g, p);
    let Some(sought) = crate::diplomacy::seeks_peace(g, p, their, &plan) else { return };
    let (our_want, their_want) = (sought.our_want, sought.their_want);
    let item = peace_item();
    if !g.player_can_trade_item(p, human, &item, true) || !g.player_can_trade_item(human, p, &item, true) {
        return;
    }
    if crate::diplomacy::keeps_marching(g, p, their, &sought) {
        return;
    }
    let mut ours = vec![item.clone()];
    let mut theirs = vec![item];
    if their_want > our_want {
        let tribute = crate::trade::peace_tribute(g, p, human, their_want - our_want);
        // Fight on when our army is at their next city and the tribute does not pay for it (as
        // `diplomacy::manage`).
        if sought.cash_out() {
            let at_gates = crate::diplomacy::end_war_val(g, team, their) - our_want;
            if at_gates > 0 && crate::trade::deal_val(g, p, human, &tribute, false, 1) < at_gates {
                return;
            }
        }
        theirs.extend(tribute); // reparations from them
    } else if our_want > their_want {
        ours.extend(crate::trade::peace_tribute(g, human, p, our_want - their_want)); // sweeten so they accept
    }
    crate::trace!(g, p, "offers peace to the human {:?}", human);
    if g.controller(human).consider_offer(g, human, p, &ours, &theirs) {
        g.implement_deal(p, human, &ours, &theirs, false);
    }
}

/// Offer the human a resource of theirs we want, paid for with a surplus of ours or with gold
/// (`trade::buy_resource_offer`), at peace with a human it does not dislike and is not about to
/// attack, and only when the AI would take the deal itself.
fn offer_resource_trade(g: &mut Game, p: PlayerId, human: PlayerId) {
    let (team, their) = (g.players[p].team, g.players[human].team);
    if crate::diplomacy::relation(g, p, human) < 0 || crate::diplomacy::preparing_target(g, team) == Some(their) || !contact_due(g, p, human, "CONTACT_TRADE_BONUS") {
        return;
    }
    let Some((ours, theirs)) = crate::trade::buy_resource_offer(g, p, human) else { return };
    // Only a deal the AI would accept itself.
    if !crate::diplomacy::consider_offer(g, p, human, &theirs, &ours) {
        return;
    }
    let got = BonusType::from_usize(theirs[0].data as usize);
    crate::trace!(g, p, "offers to buy {} from the human {:?}", g.d.bonuses[got].base.type_, human);
    if g.controller(human).consider_offer(g, human, p, &ours, &theirs) {
        g.implement_deal(p, human, &ours, &theirs, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::controller::Controller;
    use std::sync::{Arc, Mutex};

    /// A human's stand-in that writes down what it is offered and refuses it.
    #[derive(Default)]
    struct Asked(Mutex<Vec<Vec<TradeData>>>);

    impl Controller for Asked {
        fn consider_offer(&self, _g: &Game, _p: PlayerId, _from: PlayerId, they_give: &[TradeData], _we_give: &[TradeData]) -> bool {
            self.0.lock().unwrap().push(they_give.to_vec());
            false
        }
    }

    /// The AI sells a human the wars it would sell an AI: not one it presses to the end, but that one
    /// too when nothing happens in it, and any it is losing.
    #[test]
    fn a_human_is_offered_no_peace_in_a_war_the_ai_presses() {
        for (edge, turns, losing, offered) in [(150, 12, false, true), (400, 12, false, false), (400, 20, false, true), (20, 12, true, true)] {
            let mut g = crate::testkit::one_landmass_game(43);
            let (ai, human) = (PlayerId(0), PlayerId(1));
            let asked = Arc::new(Asked::default());
            g.controllers[human] = asked.clone();
            g.players[human].human = true;
            g.player_init_city(ai, 4, 5, true, true);
            g.player_init_city(human, 15, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            let (ta, th) = (g.players[ai].team, g.players[human].team);
            g.team_meet(ta, th, false);
            g.team_declare_war(ta, th, true, None);
            for (a, b) in [(ta, th), (th, ta)] {
                g.teams[a].ai_at_war_counter[b] = turns;
            }
            g.players[human].power = 1000;
            g.players[ai].power = 1000 * edge / 100;
            if losing {
                g.teams[th].ai_war_success[ta] = 100;
            }
            assert_eq!(crate::diplomacy::press_conquest(&g, ta, th), edge == 400);
            let turn = (0..200).find(|&t| {
                g.setup.game_turn = t;
                contact_due(&g, ai, human, "CONTACT_PEACE_TREATY")
            });
            assert!(turn.is_some());
            let v = View::new(&g, ai);
            to_humans(&mut g, &v);
            assert_eq!(!asked.0.lock().unwrap().is_empty(), offered, "power {edge}%, turn {turns} of the war");
        }
    }
}
