//! The AI's world ritual (docs/CARDS.md, "World rituals"): the project whose completion brings the
//! civilization's world spell (an untargeted one takes effect at completion, so the ritual is
//! started when its moment holds: `world_spells::ready_for_ritual`; a targeted one as soon as the
//! rest holds, unless the civilization's own condition, [`civ_gate`], waits for a use). Once a
//! turn, after the empire decisions, a player with no cast pending and
//! no ritual under way starts it in its city with the most production, when it has at least two cities (one if it may hold no more),
//! no city in peril, and that city completes it within [`MAX_TURNS`] turns. The AI never sets a
//! ritual under way aside (any project: every project is a ritual, ffh-core's `ffh::rituals`):
//! nothing it queues goes in front of one ([`locked`]), so only losing the city ends it. It never
//! tries a gold hurry on one (the rules refuse it); its population hurries are for urgent units
//! only (`empire::hurry`), as for any other build. A civilization's own condition ([`civ_gate`]) can hold a ritual back.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::view::View;

/// The most turns of its best city's production a world ritual may take for the AI to start it.
pub const MAX_TURNS: i32 = 20;

/// The chance (per mille) that city `c` falls, with the reinforcements that can arrive in time,
/// at which the AI gives up a ritual's progress for a defender. `oracle::city_holds`
/// (`forecast::holds`) plays the rules' battles of the enemy stacks in reach against the garrison;
/// as the ledger's `holds2_reinforced` (docs/CALIBRATION.md) its answers are ordered: under 10%
/// predicted, 5% of the cities fell; from 20% on, 12-18% and more. A lost city costs far more than
/// a ritual's progress, so the bar is well under an even chance.
pub const GIVE_UP_PERMILLE: i32 = 250;

/// Is city `c` building a ritual (any project) with production in it (the AI puts nothing in
/// front of it: that would lose its production)? Not while an enemy force in reach is a credible
/// threat to take the city ([`GIVE_UP_PERMILLE`]): a unit in sight that the garrison holds does
/// not interrupt the ritual.
pub fn locked(g: &Game, c: CityId) -> bool {
    g.city_ritual_in_progress(c).is_some() && !in_danger(g, c)
}

/// Is an enemy force in reach a credible threat to take city `c` ([`GIVE_UP_PERMILLE`])?
pub fn in_danger(g: &Game, c: CityId) -> bool {
    let city = &g.cities[c];
    let Some(plot) = g.map.plot_xy(city.x, city.y) else { return false };
    // (The forecast only where a threat is in sight: it floods the enemy stacks' paths.)
    if crate::production::local_threat(g, city.owner, plot, 3) == 0 {
        return false;
    }
    let hold = crate::oracle::city_holds(g, None, &mut crate::reach::Flood::default(), c);
    hold.threat && hold.p_fall_reinforced >= GIVE_UP_PERMILLE
}

/// Once a turn: start the world ritual where and when it is worth it (module doc).
pub fn turn(g: &mut Game, v: &View) {
    let p = v.p;
    let Some(pr) = g.player_world_ritual(p) else { return };
    if g.player_world_ritual_pending(p, pr) || g.player_world_ritual_city(p, pr).is_some() {
        return;
    }
    if !civ_gate(g, p, pr) {
        return;
    }
    // An untargeted world spell takes effect at the ritual's completion (docs/CARDS.md): the
    // ritual starts when the spell's moment holds (`world_spells::ready`), not the cast.
    if g.world_ritual_spell(pr).is_some_and(|s| !g.world_spell_targeted(s) && !crate::world_spells::ready_for_ritual(g, p, s)) {
        return;
    }
    let n = g.players[p].num_cities();
    let needed = if g.players[p].max_cities == 1 { 1 } else { 2 };
    if n < needed || !v.peril.is_empty() {
        return;
    }
    let Some(c) = g.players[p].cities.iter().copied().max_by_key(|&c| (g.city_current_production_difference(c, false, false), std::cmp::Reverse(c))) else { return };
    if !g.city_can_create(c, pr, false, false) || g.city_production_turns_left_project(c, pr, 0) > MAX_TURNS {
        return;
    }
    // (An empire order stays at the head of the queue.)
    if g.cities[c].order_queue.first().is_some_and(|o| o.empire) || locked(g, c) {
        return;
    }
    let d = g.d;
    crate::trace!(g, p, "world ritual {} in {}", d.projects[pr].base.type_, g.cities[c].name);
    g.tel_decision(p, "production", &d.projects[pr].base.type_, "world_ritual", 0, String::new);
    crate::production_alloc::push(g, crate::production_alloc::Writer::Ritual, c, OrderType::ORDER_CREATE, pr.i(), -1, false, false, false, false);
}

/// A civilization's own condition to start its ritual `pr`: Upgrade (the Luchuirp's: a stack of
/// Reinforced on each golem) only with 4 or more golems; Frozen Passage (the Illians') only when
/// it has a target worth casting at now (`civs::illians::frozen_passage_has_use`), looked for
/// every [`FROZEN_PASSAGE_EVERY`] turns (staggered by player; on the other turns, no). And the
/// spells whose own requirement can fail for good, when the completed ritual would bring nothing:
/// Hyborem's Whisper only with the third Ashen Veil city it needs, Rally only under Crusade, For
/// the Horde only at peace with the barbarians.
pub(crate) fn civ_gate(g: &Game, p: PlayerId, pr: ProjectType) -> bool {
    let d = g.d;
    match d.projects[pr].base.type_.as_str() {
        "PROJECT_RITUAL_UPGRADE" => {
            let golem = d.t::<PromotionType>("PROMOTION_GOLEM");
            g.players[p].units.iter().filter(|&&u| g.units.contains(u) && g.units[u].has_promotion[golem]).count() >= 4
        }
        "PROJECT_RITUAL_FROZEN_PASSAGE" => (g.game_turn() + p.0 as i32) % FROZEN_PASSAGE_EVERY == 0 && crate::civs::illians::frozen_passage_has_use(g, p),
        "PROJECT_RITUAL_HYBOREMS_WHISPER" => g.cf_get_ashen_veil_city(3).is_some(),
        "PROJECT_RITUAL_RALLY" => g.player_is_civic(p, d.t::<CivicType>("CIVIC_CRUSADE")),
        "PROJECT_RITUAL_FOR_THE_HORDE" => !g.at_war(g.players[p].team, g.barbarian_team()),
        _ => true,
    }
}

/// How often (turns) the AI looks for a use of Frozen Passage before starting its ritual
/// ([`civ_gate`]): the search scores every water plot in range of our borders. Ad hoc.
pub const FROZEN_PASSAGE_EVERY: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    /// A ritual whose spell could not take effect is not started: Hyborem's Whisper before a third
    /// Ashen Veil city that is no capital, Rally without Crusade, For the Horde at war with the
    /// barbarians.
    #[test]
    fn a_ritual_waits_for_what_its_spell_requires() {
        let mut g = crate::testkit::one_landmass_game_with(31, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let gate = |g: &Game, name: &str| civ_gate(g, us, d.t::<ProjectType>(name));
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let cities: Vec<CityId> = [(3, 5), (7, 5), (11, 5), (15, 5)].iter().map(|&(x, y)| g.player_init_city(them, x, y, true, true)).collect();
        for &c in &cities[..3] {
            g.city_set_has_religion(c, veil, true, false, false);
        }
        assert!(!gate(&g, "PROJECT_RITUAL_HYBOREMS_WHISPER"), "two besides the capital");
        g.city_set_has_religion(cities[3], veil, true, false, false);
        assert!(gate(&g, "PROJECT_RITUAL_HYBOREMS_WHISPER"));

        let crusade = d.t::<CivicType>("CIVIC_CRUSADE");
        assert!(!gate(&g, "PROJECT_RITUAL_RALLY"));
        g.players[us].civics[d.t::<CivicOptionType>("CIVICOPTION_CULTURAL_VALUES")] = Some(crusade);
        assert!(gate(&g, "PROJECT_RITUAL_RALLY"));

        let (team, barbarians) = (g.players[us].team, g.barbarian_team());
        for war in [true, false] {
            g.teams[team].at_war[barbarians] = war;
            g.teams[barbarians].at_war[team] = war;
            assert_eq!(gate(&g, "PROJECT_RITUAL_FOR_THE_HORDE"), !war);
        }
    }
}
