//! The `FortifyBuilding` demand (docs/AI_ARCHITECTURE.md, 7.2 "Standing force & fortifications";
//! Phase 5b): a city whose Layer 1 `lost` at the arrival of the hostile stacks in sight improves
//! meaningfully with its next guard-upgrading building (the Palisade, the Walls, ...), a building
//! it finishes before the soonest of them can stand next to it, builds it. Registered in
//! `ext.rs` as a demand generator (`ext::defence_demand`); read by the ladder of a directly ruled
//! city (`production::decide`) and by the governor's (`governor::decide`) where they build
//! garrisons.
//!
//! **The read** is `oracle::lost_with_building`: the rules' forecast of each stack in sight
//! (within `oracle::FORTIFY_RADIUS` plots, able to stand next to the city within
//! `oracle::FORTIFY_TURNS` turns) attacking the garrison on its arrival, read as Layer 1's `lost`
//! at `eta` 0, as the guards will stand then and if the building stood there (the guards of the
//! type it gives, its city defence); the counterfactual plays on a copy of the game.
//!
//! **Before or after the soldier.** Where the ladder or the governor would train a soldier (the
//! survival step, a second defender, the quota), the demand is asked with that soldier: the
//! soldier's read is `lost` with it standing in the city in its own squad (soldiers do not fight
//! in the guards' squad, docs/SIEGES.md), counted only if it is trained before the soonest stack
//! arrives; the building goes first only when its `lost` is lower. Elsewhere the building is
//! asked alone: after the garrison quota, and each turn by `production::emergency`, which puts it
//! in front of the build under way.
//!
//! **Bounds.** One demand per city, for its next upgrade only. None in a city that is besieged (its
//! guards' type change waits for the siege's end), none when the building does not finish before
//! the soonest stack in sight can stand next to the city, none for a gain under [`FORTIFY_GAIN`].
//!
//! **Cost.** The forecasts run only once the cheap tests pass: an upgrade within
//! `oracle::FORTIFY_TURNS` turns, a hostile unit within `oracle::FORTIFY_RADIUS` plots, and the
//! upgrade finished before the soonest stack's eta (`oracle::arrival_eta`, the reach alone). The
//! copies of the game are made only when the read as it stands is at least [`FORTIFY_GAIN`] above
//! its floor (`lost` at falls of 0, which no building goes under). Asked by every city every turn
//! (`production::emergency`), the demand cost 13.6% of the game's CPU in the games it did not
//! change before those two tests, 1.2% after (docs/AI_LOG.md, "The fortification demand on
//! `lost_with_building`").

use ffh_core::engagement::ForecastCopies;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::oracle::{self, Change};
use crate::reach::Flood;

/// The least improvement of `lost` at the arrival (per mille) a fortification must buy.
pub const FORTIFY_GAIN: i32 = 50;

/// A fortification the demand asks for, and the reads that made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fortify {
    pub building: BuildingType,
    /// Turns to build it.
    pub turns: i32,
    /// Turns until the soonest stack in sight can stand next to the city.
    pub eta: i32,
    /// `lost` at the arrival without the building, with it, and with the soldier the step would
    /// train (`None`: asked alone).
    pub lost: i32,
    pub lost_with: i32,
    pub lost_soldier: Option<i32>,
}

/// Any unit that can take part in an attack on our city `c` (`forecast::raider`) within
/// [`oracle::FORTIFY_RADIUS`] plots: the cheap test before the forecasts.
fn raider_in_sight(g: &Game, p: PlayerId, c: CityId) -> bool {
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let r = oracle::FORTIFY_RADIUS;
    for dx in -r..=r {
        for dy in -r..=r {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            if g.map.plots[q].units.iter().any(|&u| g.units[u].owner != p && crate::forecast::raider(g, p, u)) {
                return true;
            }
        }
    }
    false
}

/// The demand for our city `c` (module comment), with `soldier` the defender the step asking
/// would train instead (`None`: asked alone).
pub fn demand(g: &Game, c: CityId, soldier: Option<UnitType>) -> Option<Fortify> {
    let p = g.cities[c].owner;
    if g.player_is_barbarian(p) || g.city_is_besieged(c) {
        return None;
    }
    let (building, turns) = crate::production::guard_upgrade(g, c)?;
    if turns > oracle::FORTIFY_TURNS || !raider_in_sight(g, p, c) {
        return None;
    }
    // It finishes before the soonest stack in sight can stand next to the city (the reach alone).
    let mut flood = Flood::default();
    if turns > oracle::arrival_eta(g, &mut flood, c)? {
        return None;
    }
    let copies = ForecastCopies::new(g);
    let now = oracle::on_arrival(g, &copies, &mut flood, c);
    let eta = now.eta?;
    // No building reads under the floor (`lost` at falls of 0): a read that cannot fall by the
    // gain asks for no copy. (The guards by the eta are never fewer nor of a lower rank than now.)
    if now.lost - now.floor < FORTIFY_GAIN {
        return None;
    }
    let base = oracle::lost_by_eta(g, &mut flood, c, &now);
    if base.lost - base.floor < FORTIFY_GAIN {
        return None;
    }
    let with = oracle::lost_changed(g, &mut flood, c, &now, Change::Building(building));
    if base.lost - with.lost < FORTIFY_GAIN {
        return None;
    }
    let mut out = Fortify { building, turns, eta, lost: base.lost, lost_with: with.lost, lost_soldier: None };
    if let Some(u) = soldier {
        // The soldier counts if it stands before the soonest stack arrives.
        let lost_soldier = if g.city_production_turns_left_unit(c, u, 0) <= eta { oracle::lost_changed(g, &mut flood, c, &now, Change::Soldier(u)).lost } else { base.lost };
        out.lost_soldier = Some(lost_soldier);
        if with.lost >= lost_soldier {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_sim::tests::set_guards;
    use crate::testkit::one_landmass_game;

    /// Our city (player 0, at (4, 5); not our capital, whose Palace gives better guards) with
    /// `guards` Town Guards, and `n` of `unit` of player 1 (at war with us) `dist` plots east of it.
    fn threatened_city(guards: usize, unit: &str, n: usize, dist: i32) -> (Game, CityId) {
        let mut g = one_landmass_game(21);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_init_city(us, 9, 8, true, true);
        let c = g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 15, 5, true, true);
        let (ut, tt) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ut, tt, false, None);
        set_guards(&mut g, c, "UNIT_TOWN_GUARD", guards);
        let t = g.d.t::<UnitType>(unit);
        for _ in 0..n {
            g.player_init_unit(them, t, 4 + dist, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
        }
        (g, c)
    }

    /// City `c`'s Palisade with production put in so that it takes `turns` turns to finish.
    fn palisade_in(g: &mut Game, c: CityId, turns: i32) -> BuildingType {
        let b = g.d.t::<BuildingType>("BUILDING_PALISADE");
        let needed = g.city_production_needed_building(c, b);
        let put = (0..needed).rev().find(|&put| {
            g.cities[c].building_production[b] = put;
            g.city_production_turns_left_building(c, b, 0) == turns
        });
        assert!(put.is_some(), "the Palisade can take {turns} turns");
        b
    }

    /// The building's read (`oracle::lost_with_building`) in this setup: without it and with it.
    fn reads(g: &Game, c: CityId, b: BuildingType) -> (oracle::Arrival, oracle::Arrival) {
        let copies = ForecastCopies::new(g);
        oracle::lost_with_building(g, &copies, &mut Flood::default(), c, b).expect("a stack in sight")
    }

    /// Four Warriors two turns away from a city with two Town Guards: Palisade Guards, grown by
    /// the Palisade's defence, hold where the Town Guards fall; built in time, the city gets it.
    #[test]
    fn a_palisade_that_helps_and_finishes_in_time_is_demanded() {
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 4, 3);
        let b = palisade_in(&mut g, c, 1);
        assert_eq!(crate::production::guard_upgrade(&g, c), Some((b, 1)));
        let guards = g.city_guard_units(c);
        let (without, with) = reads(&g, c, b);
        assert_eq!(without.eta, Some(2));
        assert!(without.lost - with.lost >= FORTIFY_GAIN, "the forecast says it helps: {without:?} {with:?}");
        let f = demand(&g, c, None).expect("the demand");
        assert_eq!((f.building, f.turns, f.eta, f.lost, f.lost_with), (b, 1, 2, without.lost, with.lost));
        // The reads play on copies: the game keeps its guards, and has no Palisade.
        assert_eq!(g.city_num_building(c, b), 0);
        assert_eq!(g.city_guard_units(c), guards);
        assert!(guards.iter().all(|&u| g.units[u].unit_type == g.d.t::<UnitType>("UNIT_TOWN_GUARD")));
    }

    /// A Palisade already in the queue, behind another build, is still the next upgrade, with the
    /// production put into it: the demand does not depend on the queue (the emergency switch asks
    /// `decide` whether clearing the queue gets a defence).
    #[test]
    fn a_queued_palisade_is_still_demanded() {
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 4, 3);
        let b = palisade_in(&mut g, c, 1);
        let alone = demand(&g, c, None).expect("the demand");
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, true, true);
        g.city_push_order(c, OrderType::ORDER_CONSTRUCT, b.i(), -1, false, false, true, true);
        assert_eq!(g.city_first_building_order(c, b), Some(1));
        assert_eq!(crate::production::guard_upgrade(&g, c), Some((b, 1)));
        assert_eq!(demand(&g, c, None), Some(alone));
    }

    /// The read with the Palisade plays on a copy whose guards are the same units, retyped in
    /// place (the forecast's seed is drawn from its units: the read and its counterfactual play
    /// the same battles), each at its damage.
    #[test]
    fn the_counterfactual_keeps_the_guards_units() {
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 4, 3);
        let b = palisade_in(&mut g, c, 1);
        let guards = g.city_guard_units(c);
        let hurt = guards[0];
        g.units[hurt].damage = 30;
        let s = oracle::changed_copy(&g, c, Change::Building(b), 0);
        assert_eq!(s.city_num_building(c, b), 1);
        assert_eq!(s.city_guard_units(c), guards);
        let palisade_guard = g.d.t::<UnitType>("UNIT_PALISADE_GUARD");
        assert!(guards.iter().all(|&u| s.units[u].unit_type == palisade_guard));
        assert_eq!(s.units[hurt].damage, 30);
    }

    /// The same threat with a Palisade that finishes after the stack can stand next to the city
    /// (three turns against two), or in more than `oracle::FORTIFY_TURNS`: no demand.
    #[test]
    fn a_palisade_that_cannot_finish_in_time_is_not_demanded() {
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 4, 3);
        palisade_in(&mut g, c, 3);
        assert_eq!(demand(&g, c, None), None);
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 4, 3);
        palisade_in(&mut g, c, oracle::FORTIFY_TURNS + 1);
        assert_eq!(demand(&g, c, None), None);
    }

    /// One Warrior against two Town Guards: the city holds without the Palisade, so the forecast
    /// says it does not help, and there is no demand.
    #[test]
    fn a_palisade_that_does_not_help_is_not_demanded() {
        let (mut g, c) = threatened_city(2, "UNIT_WARRIOR", 1, 3);
        let b = palisade_in(&mut g, c, 1);
        let (without, with) = reads(&g, c, b);
        assert!(without.lost - with.lost < FORTIFY_GAIN, "{without:?} {with:?}");
        assert_eq!(demand(&g, c, None), None);
    }
}
