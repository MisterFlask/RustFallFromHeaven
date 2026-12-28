//! The AI's squads (docs/ENGAGEMENTS.md, "Squads"): every squad of an AI player stays Auto, and
//! a body (an army, a garrison, the loose units on a plot) whose squads could be fewer (units that
//! arrived formed squads of one) is auto-sorted, at the start of the player's turn (for its
//! attacks), at its end (for the battles it defends before its next turn), and once its cities have
//! trained that turn's units ([`after_training`]).

use ffh_core::game::Game;
use ffh_core::ids::PlayerId;

/// Auto-sorts player `p`'s bodies whose squads could be fewer (nothing to do: no sync).
pub fn turn(g: &mut Game, p: PlayerId) {
    for (plot, body) in g.squad_bodies_to_sort(p) {
        let _ = g.squad_auto_sort_body(p, plot, body);
    }
}

/// The same once player `p`'s cities have trained the turn's units, for the battles before it plays
/// again: a new soldier whose row is full in every squad of the garrison stands in one of its own,
/// and a city under attack that trains one each turn met each attack with that one. Not a human's
/// squads (its controller passes the rules' hooks on to the AI) nor the barbarians'.
pub fn after_training(g: &mut Game, p: PlayerId) {
    if g.players[p].alive && !g.players[p].human && !g.player_is_barbarian(p) {
        turn(g, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::controller::AiHook;
    use ffh_data::*;

    /// An Archer trained into a garrison whose squad holds three already (the back row full) does
    /// not stay alone when the turn's processing ends.
    #[test]
    fn a_unit_trained_after_the_turn_is_sorted_into_a_squad() {
        let mut g = crate::testkit::one_landmass_game(21);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let archer = g.d.t::<UnitType>("UNIT_ARCHER");
        let lone = |g: &Game| g.squad_layouts_at(p, g.city_plot(c)).iter().filter(|l| l.units().len() == 1 && l.units().iter().all(|&(u, _)| !g.unit_is_city_guard(u))).count();
        for n in 1..=6 {
            g.player_init_unit(p, archer, 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            g.player_army_sync(p);
            g.ai_hook(p, AiHook::PlayerTurnPost(p));
            let k = (n + g.player_squad_places(p) - 1) / g.player_squad_places(p);
            let squads = g.squad_layouts_at(p, g.city_plot(c)).iter().filter(|l| l.units().iter().any(|&(u, _)| !g.unit_is_city_guard(u))).count() as i32;
            assert_eq!(squads, k, "{n} Archers in as few squads as hold them");
            assert!(n == 1 || g.player_squad_places(p) == 1 || lone(&g) == 0, "{n} Archers, none alone");
        }
    }
}
