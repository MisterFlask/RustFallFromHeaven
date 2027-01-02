//! Vassal states (docs/AI.md, "Vassal states"; the owner's decisions, 2026-10-21 and 2026-12-31): a
//! civilization becomes a vassal only by losing a war. In peace it never asks to and refuses when
//! asked, however far behind it is: a vassal cannot win.
//!
//! - **Holding an enemy's capital** long enough (`ffh_core::capitulation`) -- demand its
//!   capitulation, which it cannot refuse ([`demand`]). Nobody offers one.
//!
//! - **A Dominion of its own cities** (docs/VASSALS.md, section 4): of the cities, at least
//!   `VASSAL_MIN_CITIES`, that the best plan for the empire hands over (`city_plans::hand_over`;
//!   [`form_own`]).
//! - **A conquered city** (docs/VASSALS.md, section 5): kept unless the best plan does without it
//!   (`city_plans::keeps`); then given to the Dominion of the old owner's civilization with the most
//!   cities, else a new one is formed of it when Form a Dominion is offered ([`capture_choice`]). The
//!   human's advisor suggests the same.
//!
//! As the master: a vassal is taken unless its wars would drag us into one we would lose
//! or against a friend (the rules make the master join its vassal's wars); a capitulation is taken
//! unless we can soon take the loser's last cities ourselves.
//!
//! Only what a human could see is read: power, technologies, the world's score shares, distance,
//! wars and their success. Pure functions of the game state; no RNG, no saved state.

use ffh_core::controller::{CaptureVassalOffer, ConqueredCityChoice, ConqueredCityQuestion};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::*;
use ffh_data::*;

use crate::diplomacy::{is_team_leader, relation};

pub fn vassal_item(surrender: bool) -> TradeData {
    let item_type = if surrender { TradeableItem::TRADE_SURRENDER } else { TradeableItem::TRADE_VASSAL };
    TradeData { item_type, data: 0, offering: false, hidden: false }
}

fn is_vassal_item(t: &TradeData) -> bool {
    matches!(t.item_type, TradeableItem::TRADE_VASSAL | TradeableItem::TRADE_SURRENDER)
}

fn team_leader(g: &Game, t: TeamId) -> Option<PlayerId> {
    g.player_ids().find(|&q| g.players[q].alive && g.players[q].team == t)
}

/// Does `team` hold `enemy`'s capital towards its capitulation (`ffh_core::capitulation`), due or not yet?
pub fn holds_capital(g: &Game, team: TeamId, enemy: TeamId) -> bool {
    g.team_capitulation_bar(enemy, team).is_none() && g.team_capital_hold(enemy, team).is_some_and(|h| h.city.is_some())
}

/// The turns past the day a capitulation fell due in which we would rather take the loser's last cities
/// whether or not an army is on its way ([`conquers_instead`]).
const CONQUEST_GRACE: i32 = 10;

/// Would `p` rather take the last cities of `enemy` than its capitulation: two or fewer, it can
/// (`diplomacy::press_conquest`), and it is soon: [`CONQUEST_GRACE`] turns past the day the capitulation
/// fell due, longer only while an operation against them is under way?
fn conquers_instead(g: &Game, p: PlayerId, enemy: TeamId) -> bool {
    let team = g.players[p].team;
    g.teams[enemy].num_cities <= 2
        && crate::diplomacy::press_conquest(g, team, enemy)
        && (g.team_capital_hold(enemy, team).is_none_or(|h| h.turns - h.need < CONQUEST_GRACE) || crate::campaign::under_way(g, p, enemy).is_some())
}

/// Demands every capitulation due to `p`'s team (`ffh_core::capitulation`; once per turn, before the
/// rest of it is planned), but those of civilizations it can take the last cities of
/// ([`conquers_instead`]).
pub fn demand(g: &mut Game, p: PlayerId) {
    let team = g.players[p].team;
    if g.players[p].human || !is_team_leader(g, p) {
        return;
    }
    let due: Vec<TeamId> = g.civ_team_ids().filter(|&e| g.team_capitulation_due(e, team)).collect();
    for e in due {
        let Some(loser) = team_leader(g, e) else { continue };
        let take = !conquers_instead(g, p, e);
        g.tel_decision(p, "capitulation", if take { "demanded" } else { "conquer_instead" }, "capital_held", e.0 as i64, String::new);
        if take {
            crate::trace!(g, p, "demands the capitulation of team {:?}", e);
            g.player_demand_capitulation(p, loser);
        }
    }
}

/// `consider_offer` for a deal in which we would become `from`'s vassal (`we_give` holds the
/// vassal or capitulation item): agree to every capitulation that is due
/// (`ffh_core::capitulation`), and never to a vassalage in peace. `None` when the deal is not of that kind. `tel`: record the decision in telemetry (not for a preview).
pub fn agree(g: &Game, p: PlayerId, from: PlayerId, we_give: &[TradeData], tel: bool) -> Option<bool> {
    let item = we_give.iter().find(|t| is_vassal_item(t))?;
    if g.players[p].human || !we_give.iter().all(|t| is_vassal_item(t) || t.item_type == TradeableItem::TRADE_PEACE_TREATY) {
        return Some(false);
    }
    let master = g.players[from].team;
    let yes = item.item_type == TradeableItem::TRADE_SURRENDER && g.team_capitulation_due(g.players[p].team, master);
    if tel {
        g.tel_decision(p, "vassal_asked", if yes { "agreed" } else { "refused" }, "", master.0 as i64, String::new);
    }
    Some(yes)
}

/// `consider_offer` for a deal in which `from` would become our vassal (`they_give` holds the
/// item and we give nothing): take it unless its wars would drag us into one we would lose or
/// against a friend, or, for a capitulation, unless we can soon take its last cities ourselves.
/// `None` when the deal is not of that kind. `tel` as for [`agree`].
pub fn accept_master(g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData], tel: bool) -> Option<bool> {
    let item = they_give.iter().find(|t| is_vassal_item(t))?;
    if !we_give.is_empty() {
        return Some(false);
    }
    let team = g.players[p].team;
    let them = g.players[from].team;
    let ours = g.team_get_power(team, true).max(1) as i64;
    let mut yes = true;
    let mut why = "take";
    if item.item_type == TradeableItem::TRADE_VASSAL {
        for x in g.civ_team_ids() {
            if x == team || x == them || !g.team_is_alive(x) || !g.at_war(them, x) || g.at_war(team, x) {
                continue;
            }
            let friend = team_leader(g, x).is_some_and(|q| relation(g, p, q) >= 2);
            if g.teams[team].force_peace[x] || !g.team_can_change_war_peace(team, x, false) || friend || g.team_get_power(x, true) as i64 > ours {
                yes = false;
                why = "their_wars";
                break;
            }
        }
    } else if conquers_instead(g, p, them) {
        yes = false;
        why = "conquer_instead";
    }
    if tel {
        g.tel_decision(p, "vassal_taken", if yes { "accepted" } else { "refused" }, why, them.0 as i64, String::new);
    }
    Some(yes)
}

/// The cities `p` would form a vassal of ([`form_own`]): those its best plan for the empire hands
/// over (`city_plans::hand_over`); `None` when it keeps them all, for a human, or when the rules
/// refuse.
pub fn form_own_pick(g: &Game, p: PlayerId) -> Option<Vec<CityId>> {
    let least = g.d.defines.vassal_min_cities.max(1) as usize;
    if g.players[p].human || g.player_is_barbarian(p) || g.players[p].cities.len() <= least || g.team_is_a_vassal(g.players[p].team) {
        return None;
    }
    crate::city_plans::hand_over(g, p, least).filter(|cities| g.player_form_vassal_refusal(p, cities).is_none())
}

/// What conqueror `p` does with city `c` it is taking (docs/VASSALS.md, section 5) when its best
/// plan for the empire does without it (`city_plans::keeps`): give the city to the vassal of
/// `q.give_to` with the most cities (ties to the lower id), else form a new vassal of it when Form
/// a vassal is offered. `None`: keep it, or decide as before.
/// `tel`: count the choice as a `tel_decision` `capture_vassal`.
pub fn capture_choice(g: &Game, p: PlayerId, c: CityId, q: &ConqueredCityQuestion, tel: bool) -> Option<ConqueredCityChoice> {
    if g.player_is_barbarian(p) {
        return None;
    }
    let give = q.give_to.iter().copied().max_by_key(|&v| (g.players[v].cities.len(), std::cmp::Reverse(v)));
    let choice = match give {
        Some(v) => ConqueredCityChoice::GiveTo(v),
        None if q.form_vassal == CaptureVassalOffer::Offered => ConqueredCityChoice::FormVassal,
        None => return None,
    };
    if crate::city_plans::keeps(g, p, c, q) {
        return None;
    }
    if tel {
        let (how, value) = match choice {
            ConqueredCityChoice::GiveTo(v) => ("give", v.0 as i64),
            _ => ("form", g.cities[c].population as i64),
        };
        crate::trace!(g, p, "{} conquered city {:?} ({}, size {}; {} cities)", how, c, g.d.text.name(&g.cities[c].name), g.cities[c].population, g.players[p].cities.len());
        g.tel_decision(p, "capture_vassal", how, "costs_more_than_it_makes", value, String::new);
    }
    Some(choice)
}

/// Forms a vassal of `p`'s own cities when [`form_own_pick`] picks them. Whether it did.
pub fn form_own(g: &mut Game, p: PlayerId) -> bool {
    let Some(cities) = form_own_pick(g, p) else { return false };
    let cost: i32 = cities.iter().map(|&c| g.city_maintenance(c)).sum();
    let Some(v) = g.player_form_vassal(p, &cities) else { return false };
    crate::trace!(g, p, "forms vassal {:?} of {} cities (maintenance {} gold a turn), keeps {}", v, cities.len(), cost, g.players[p].cities.len());
    true
}

/// AI master direction of its vassals (docs/VASSALS.md, section 6): mobilizes vassals when
/// preparing or fighting a war of conquest, sets Assault on the master's war target, and returns
/// them to Steady (or Economy when the master is in financial trouble) at peace. Economy lasts until
/// the master keeps the research share it wants again, not until the slider first leaves the trouble:
/// a mandate that turns every few turns has the vassal train soldiers and scrap them.
pub fn direct_vassals(g: &mut Game, p: PlayerId, war_target: Option<CityId>) {
    if g.players[p].human || g.player_is_barbarian(p) {
        return;
    }
    let vassals = g.player_vassals(p);
    if vassals.is_empty() {
        return;
    }
    let team = g.players[p].team;
    let at_full_war = g.civ_team_ids().any(|o| o != team && !g.team_is_barbarian(o) && g.team_is_alive(o) && g.team_at_full_war(team, o));
    let preparing = crate::diplomacy::preparing_target(g, team).is_some();
    let broke = crate::production::financial_trouble(g, p);

    let recovered = crate::economy::spend_pct(g, p) >= crate::finance::target_research(false);
    let mandate = |g: &Game, v: PlayerId| if at_full_war || preparing {
        ffh_core::vassals::VassalMandate::Mobilize
    } else if broke || !recovered && crate::finance::economy_vassal(g, v) {
        ffh_core::vassals::VassalMandate::Economy
    } else {
        ffh_core::vassals::VassalMandate::Steady
    };
    let wp = match war_target {
        Some(c) if at_full_war && g.cities.contains(c) && !g.team_same_bloc(team, g.players[g.cities[c].owner].team) => {
            ffh_core::vassals::VassalWaypoint::Assault(c)
        }
        _ => ffh_core::vassals::VassalWaypoint::None,
    };
    for v in vassals {
        let mandate = mandate(g, v);
        let _ = g.player_set_vassal_mandate(p, v, mandate);
        let _ = g.player_set_vassal_war_offense(p, v, at_full_war || preparing);
        let _ = g.player_set_vassal_raid_offense(p, v, false);
        let _ = g.player_set_vassal_waypoint(p, v, wp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    /// Player 0 strong (Code of Laws, 30 techs, six times the power, most of the world), player 1 a
    /// one-city neighbour with 5 techs; both good.
    fn hopeless_pair() -> (Game, PlayerId, PlayerId) {
        let d = ffh_data::global();
        let mut g = one_landmass_game(31);
        let (strong, weak) = (PlayerId(0), PlayerId(1));
        g.player_found(strong, 4, 5);
        g.player_found(strong, 8, 5);
        g.player_found(weak, 14, 5);
        let (ts, tw) = (g.players[strong].team, g.players[weak].team);
        g.team_meet(ts, tw, false);
        g.team_set_has_tech(ts, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(strong), false, false);
        for (i, t) in d.techs.keys().enumerate() {
            if i < 30 {
                g.teams[ts].has_tech[t] = true;
            }
            if i < 5 {
                g.teams[tw].has_tech[t] = true;
            }
        }
        let good = Some(AlignmentType::ALIGNMENT_GOOD);
        g.players[strong].alignment = good;
        g.players[weak].alignment = good;
        g.players[strong].power = 600;
        g.players[weak].power = 100;
        g.team_score[ts] = 9000;
        g.team_score[tw] = 1000;
        (g, strong, weak)
    }

    /// However far behind it is, a civilization at peace refuses to become a vassal.
    #[test]
    fn nobody_becomes_a_vassal_in_peace() {
        let (g, strong, weak) = hopeless_pair();
        assert!(!crate::diplomacy::consider_offer(&g, weak, strong, &[], &[vassal_item(false)]));
    }

    #[test]
    fn a_capital_held_long_enough_is_a_capitulation_whatever_the_alignment() {
        let (mut g, strong, weak) = hopeless_pair();
        let (ts, tw) = (g.players[strong].team, g.players[weak].team);
        g.players[weak].alignment = Some(AlignmentType::ALIGNMENT_EVIL);
        g.team_declare_war(ts, tw, true, None);
        g.player_found(weak, 17, 8);
        g.player_found(weak, 14, 8);
        let capital = g.player_get_capital_city(weak).unwrap();
        g.city_set_population(capital, 5); // (A city of size 1 is razed.)
        g.player_acquire_city(strong, capital, true, false, true);
        let surrender = [vassal_item(true)];
        assert!(holds_capital(&g, ts, tw) && !holds_capital(&g, tw, ts));
        let need = g.team_capital_hold(tw, ts).unwrap().need;
        g.teams[tw].war_capitals.0[0].held = need - 1;
        demand(&mut g, strong);
        assert!(g.at_war(ts, tw), "a turn short");
        assert!(!crate::diplomacy::consider_offer(&g, weak, strong, &[], &surrender));
        g.teams[tw].war_capitals.0[0].held = need;
        assert!(crate::diplomacy::consider_offer(&g, weak, strong, &[], &surrender));
        // The last two cities a conqueror can take are taken, not accepted as a vassal.
        assert_eq!(g.teams[tw].num_cities, 2);
        assert!(crate::diplomacy::press_conquest(&g, ts, tw));
        demand(&mut g, strong);
        assert!(g.at_war(ts, tw));
        // Not for ever: with no army on its way, the capitulation is taken some turns later; nor by a
        // captor that cannot take them.
        for (power, held) in [(600, need + CONQUEST_GRACE), (150, need)] {
            let mut g = crate::testkit::copy_of(&g);
            g.players[strong].power = power;
            if power == 600 {
                g.teams[tw].war_capitals.0[0].held = held - 1;
                demand(&mut g, strong);
                assert!(g.at_war(ts, tw), "a turn short of the grace");
            }
            g.teams[tw].war_capitals.0[0].held = held;
            demand(&mut g, strong);
            assert!(g.teams[tw].vassal[ts] && g.teams[tw].capitulated && !g.at_war(ts, tw));
        }
    }

    /// Seven cities of player 0 (the first its capital), each making 15 hammers, on one landmass,
    /// with three players.
    fn seven_cities() -> (Game, PlayerId, Vec<CityId>) {
        let mut g = crate::testkit::one_landmass_game_of(31, 3);
        let p = PlayerId(0);
        let cities: Vec<CityId> = [(3, 4), (6, 4), (9, 4), (12, 4), (15, 4), (4, 7), (8, 7)].iter().map(|&(x, y)| g.player_init_city(p, x, y, true, true)).collect();
        for &c in &cities {
            g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 15);
        }
        (g, p, cities)
    }

    /// The distance maintenance of `p` up by `percent`.
    fn dearer(g: &mut Game, p: PlayerId, percent: i32) {
        g.players[p].distance_maintenance_modifier = percent;
        for c in g.players[p].cities.clone() {
            g.city_update_maintenance(c);
        }
    }

    /// Cities that make more than they cost stay, however short of gold their owner is; those that
    /// cost far more than they make go to a vassal, never the capital and never a human's.
    #[test]
    fn a_vassal_is_formed_only_of_cities_that_cost_more_than_they_make() {
        let (mut g, p, cities) = seven_cities();
        g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 10;
        g.players[p].commerce_percent[CommerceType::COMMERCE_CULTURE.idx()] = 0;
        assert!(crate::production::financial_trouble(&g, p));
        assert_eq!(form_own_pick(&g, p), None, "short of gold, but the cities pay for themselves");

        dearer(&mut g, p, 20_000);
        let pick = form_own_pick(&g, p).expect("cities no plan can pay for");
        assert!(pick.len() >= 3 && !pick.contains(&cities[0]), "{pick:?}");
        g.players[p].human = true;
        assert_eq!(form_own_pick(&g, p), None, "never a human's cities");
        g.players[p].human = false;

        assert!(form_own(&mut g, p));
        assert_eq!(g.players[p].cities.len(), 7 - pick.len());
        let v = g.player_ids().find(|&q| g.players[q].parent == Some(p)).expect("the new civilization");
        assert!(g.teams[g.players[v].team].vassal[g.players[p].team]);
    }

    /// A cheaper way out comes before a vassal: at a price of distance at which the cities would
    /// go, they stay once City States may be adopted.
    #[test]
    fn city_states_within_reach_keeps_the_cities_a_vassal_would_get() {
        let (mut g, p, _) = seven_cities();
        let city_states = g.d.t::<CivicType>("CIVIC_CITY_STATES");
        let tech = g.d.civics[city_states].tech_prereq.expect("a technology");
        let team = g.players[p].team;
        g.players[p].revolution_timer = 0;
        let hands_over = |g: &mut Game, known: bool, percent: i32| {
            g.teams[team].has_tech[tech] = known;
            dearer(g, p, percent);
            form_own_pick(g, p).is_some()
        };
        let kept: Vec<i32> = (0..200).map(|k| k * 10).filter(|&k| hands_over(&mut g, false, k) && !hands_over(&mut g, true, k)).collect();
        assert!(!kept.is_empty(), "City States never made the difference");
        assert!((0..200).all(|k| !hands_over(&mut g, true, k * 10) || hands_over(&mut g, false, k * 10)), "a further option never costs a city");
    }

    /// The capture rule (docs/VASSALS.md, section 5): a city worth its maintenance and its research as a
    /// Dominion's is kept; one that is not goes to the Dominion of the old owner's
    /// civilization with the most cities, else a vassal is formed of it when Form is offered.
    #[test]
    fn a_conquered_city_is_handed_over_only_when_it_costs_more_than_it_makes() {
        use ffh_core::controller::KeepLosses;
        let (mut g, p, _) = seven_cities();
        let (a, b) = (PlayerId(1), PlayerId(2));
        let c = g.player_init_city(b, 17, 8, true, true);
        let mut q = ConqueredCityQuestion { can_raze: false, gift_to: None, form_vassal: CaptureVassalOffer::Offered, give_to: Vec::new(), keep_losses: KeepLosses::default() };
        // (At the ordinary price it makes a little more than it costs, but less than the research it
        // would bring as a Dominion's.)
        dearer(&mut g, p, -50);
        assert_eq!(capture_choice(&g, p, c, &q, false), None, "it pays for itself");
        dearer(&mut g, p, 20_000);
        assert_eq!(capture_choice(&g, p, c, &q, false), Some(ConqueredCityChoice::FormVassal));
        q.give_to = vec![a, b];
        let want = if g.players[a].cities.len() >= g.players[b].cities.len() { a } else { b };
        assert_eq!(capture_choice(&g, p, c, &q, false), Some(ConqueredCityChoice::GiveTo(want)));
        q.give_to.clear();
        q.form_vassal = CaptureVassalOffer::Hidden;
        assert_eq!(capture_choice(&g, p, c, &q, false), None, "nothing to form: as before");
    }
}
