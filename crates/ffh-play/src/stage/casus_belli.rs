//! Casus belli (docs/RAIDS.md, section 14): staged saves for its screens, built by hand on a game
//! of four (seed 11, a Small world, turn 4), every civilization met, at peace, no seed's story.
//! The human `h`, the `rival` (whose row the screens show), `ally` (a third civilization) and
//! `partner` (a fourth). The defensive pacts are written as a signed pact leaves them (the flags
//! both ways and the deal that records them), staged where the rules would forbid signing one
//! (a team at war).
//! - `casus-belli-raided`: the rival's raid war on the human (its leader's declaration a moment):
//!   the human holds `Raided` against it. The human's pact with `ally`, the rival's with `partner`.
//! - `casus-belli-raider`: the human's raid war on the rival: the rival holds `Raided`. The
//!   human's pact with `ally`, the rival's with `partner`.
//! - `casus-belli-war`: the human's war of conquest on the rival, unprovoked.
//! - `casus-belli-defending`: the rival's war of conquest on the human, unprovoked (its leader's
//!   declaration a moment).

use std::path::Path;

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// A defensive pact between players `a` and `b`, as a signed one leaves it.
fn pact(g: &mut ffh_core::game::Game, a: PlayerId, b: PlayerId) {
    let d = g.deals.insert_with(|id| ffh_core::deal::Deal::new(id, a, b));
    let dp = vec![ffh_core::utils::set_trade_item(TradeableItem::TRADE_DEFENSIVE_PACT, 1)];
    g.deals[d].first_trades = dp.clone();
    g.deals[d].second_trades = dp;
    let (ta, tb) = (g.players[a].team, g.players[b].team);
    g.team_set_defensive_pact(ta, tb, true);
    g.team_set_defensive_pact(tb, ta, true);
}

/// Writes the staged save of `kind` (the module comment) into `dir`.
pub fn casus_belli(dir: &Path, kind: &str) -> Result<Json, String> {
    let mut s = super::game_with(dir, 11, 4, 3, "WORLDSIZE_SMALL", None, &[])?;
    let h = s.human;
    let others: Vec<PlayerId> = s.g.civ_player_ids().filter(|&p| p != h && s.g.players[p].alive).collect();
    let [rival, ally, partner] = others[..] else { return Err(format!("{} other civilizations, expected 3", others.len())) };
    let g = &mut s.g;
    let teams: Vec<TeamId> = [h, rival, ally, partner].iter().map(|&p| g.players[p].team).collect();
    for a in 0..4 {
        for b in a + 1..4 {
            g.team_meet(teams[a], teams[b], false);
        }
    }
    let (ht, rt) = (teams[0], teams[1]);
    match kind {
        "casus-belli-raided" => {
            pact(g, h, ally);
            g.team_declare_raid(rt, ht, true);
            pact(g, rival, partner);
            if g.team_casus_belli(ht, rt).is_none() {
                return Err("the human holds no casus belli".into());
            }
        }
        "casus-belli-raider" => {
            pact(g, rival, partner);
            g.team_declare_raid(ht, rt, false);
            pact(g, h, ally);
            if g.team_casus_belli(rt, ht).is_none() {
                return Err("the rival holds no casus belli".into());
            }
        }
        "casus-belli-war" => g.team_declare_war(ht, rt, false, None),
        "casus-belli-defending" => g.team_declare_war(rt, ht, true, None),
        other => return Err(format!("unknown stage {other}")),
    }
    // The rival talks (a leader at war refuses to for some turns).
    g.teams[rt].ai_at_war_counter[ht] = 1000;
    // Keep unrelated research and build prompts out of the shots.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for city in g.players[h].cities.clone() {
        if !g.city_is_production(city) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(city, u, false, false, false, false)) {
                g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    s.drain_log();
    let turn = s.g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! {
        "stage" => kind, "save" => paths.save.display().to_string(), "turn" => turn,
        "rival" => rival, "rival_team" => rt, "ally" => ally, "ally_team" => teams[2], "partner" => partner, "partner_team" => teams[3],
    })
}
