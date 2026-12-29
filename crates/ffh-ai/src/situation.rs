//! How a player stands against the others, in numbers, for whoever orders its plan from outside
//! (docs/AI.md, "Orders from outside"; `ffh-play`'s `plan` query): the chance to lose each city, and
//! to take each of a rival's nearest ones. The AI's own estimates (`oracle.rs`, `invasion::take`), with
//! its own sight: it sees through the fog what threatens it, and the garrison of a city it has
//! revealed (docs/AI.md, "Fog of war"). Pure reads; no decision of the AI reads this.

use ffh_core::engagement::{ForecastCopies, WarTest};
use ffh_core::game::Game;
use ffh_core::ids::*;

use crate::reach::Flood;

/// One of our cities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub city: CityId,
    /// Its own guards.
    pub guards: i32,
    /// The soldiers that stay in it ([`crate::grand_plan::garrison_soldiers`]).
    pub garrison: i32,
    /// The army units in it now, which come and go.
    pub army: i32,
    /// The percent chance it is lost within [`crate::oracle::LOST_HORIZON`] turns to those at war with
    /// us now, the barbarians among them.
    pub lost: i32,
    /// The turns until the nearest hostile stack can stand next to it (`None`: none near).
    pub eta: Option<i32>,
}

/// Our cities, in the player's order.
pub fn cities(g: &Game, p: PlayerId) -> Vec<Held> {
    let mut flood = Flood::default();
    let approach = crate::threat::Approach::of(g, &mut flood, p);
    let copies = ForecastCopies::new(g);
    g.players[p]
        .cities
        .iter()
        .map(|&c| {
            let t = crate::oracle::city_threat(g, None, &copies, &mut flood, &approach, c);
            let plot = g.city_plot(c);
            Held {
                city: c,
                guards: crate::production::counted_guards(g, c),
                garrison: crate::grand_plan::garrison_soldiers(g, c),
                army: g.map.plots[plot].units.iter().filter(|&&u| g.units[u].owner == p && crate::military::is_army_unit(g, u)).count() as i32,
                lost: (t.lost + 5) / 10,
                eta: [t.civ_eta, t.band_eta].into_iter().flatten().min(),
            }
        })
        .collect()
}

/// The strength of `p`'s team in percent of what would defend `target` against it
/// (`diplomacy::war_edge`): the measure the AI chooses its wars by.
pub fn edge(g: &Game, p: PlayerId, target: TeamId) -> i32 {
    crate::diplomacy::war_edge(g, g.players[p].team, target).clamp(0, 999) as i32
}

/// A city of a rival, were our whole army next to it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prize {
    pub city: CityId,
    pub defenders: i32,
    /// The percent chance a turn's attack takes it (`None`: no army, or no battle to forecast).
    pub take: Option<i32>,
}

/// The rival cities [`prizes`] answers for.
const PRIZES: usize = 3;
/// The most units the attack counts, the strongest first.
const FORCE: usize = 24;

/// The revealed cities of `target` nearest to ours, the nearest first.
pub fn prizes(g: &Game, p: PlayerId, target: TeamId) -> Vec<Prize> {
    let team = g.players[p].team;
    let war = if g.at_war(team, target) { WarTest::AtWar } else { WarTest::DeclareWar(target) };
    let mut army: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&u| crate::military::is_army_unit(g, u)).collect();
    army.sort_by_key(|&u| (std::cmp::Reverse(crate::view::attack_power(g, u)), u));
    army.truncate(FORCE);
    let mut near: Vec<(i32, CityId)> = g
        .player_ids()
        .filter(|&q| g.players[q].team == target)
        .flat_map(|q| g.players[q].cities.iter().copied())
        .filter(|&c| g.map.plots[g.city_plot(c)].revealed[team])
        .filter_map(|c| {
            let at = &g.cities[c];
            g.players[p].cities.iter().map(|&o| g.plot_distance(at.x, at.y, g.cities[o].x, g.cities[o].y)).min().map(|d| (d, c))
        })
        .collect();
    near.sort();
    near.truncate(PRIZES);
    near.into_iter()
        .map(|(_, c)| {
            let cp = g.city_plot(c);
            let (x, y) = g.map.xy(cp);
            let gates = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(x, y, dx, dy));
            let take = gates
                .filter(|&q| q != cp && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none())
                .find_map(|q| crate::invasion::take(g, None, &army, q, cp, &[], war))
                .map(|e| (e.p_take + 5) / 10);
            Prize { city: c, defenders: crate::production::garrison(g, g.cities[c].owner, cp).0, take }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_data::*;

    /// A bigger army beside the same city has better odds, and none has none; an enemy army next to
    /// our city makes it likelier lost.
    #[test]
    fn numbers_follow_the_armies() {
        let mut g = crate::testkit::one_landmass_game(3);
        let (p, other) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p, 5, 5, true, true);
        g.player_init_city(other, 9, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        let (team, target) = (g.players[p].team, g.players[other].team);
        g.team_meet(team, target, false);
        let theirs = g.city_plot(g.players[other].cities[0]);
        g.map.plots[theirs].revealed[team] = true;
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.player_init_unit(other, warrior, 9, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        assert_eq!(prizes(&g, p, target)[0].take, None);
        g.player_init_unit(p, warrior, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let one = prizes(&g, p, target)[0].take.unwrap();
        for _ in 0..7 {
            g.player_init_unit(p, warrior, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let eight = prizes(&g, p, target)[0].clone();
        assert!(eight.take.unwrap() > one, "{one} {eight:?}");
        assert_eq!(eight.defenders, 1);
        let safe = cities(&g, p)[0].clone();
        assert_eq!((safe.guards, safe.garrison, safe.army, safe.eta), (0, 0, 8, None));
        g.team_declare_war(team, target, false, None);
        for _ in 0..8 {
            g.player_init_unit(other, warrior, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let threatened = cities(&g, p)[0].clone();
        assert_eq!(threatened.eta, Some(0));
        assert!(threatened.lost > safe.lost, "{threatened:?}");
    }
}
