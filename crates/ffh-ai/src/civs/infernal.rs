//! Infernal (joins mid-game when the first team learns Infernal Pact). Fallow (`bIgnoreFood`):
//! their cities produce no food and never grow, so population comes only from a new city's
//! starting 3 and from Manes (`SPELL_ADD_TO_CITY`: a Manes in its own city sacrifices itself for
//! +1 population; Demonic Citizens leave no unhappiness or unhealthiness). FfH's spell value (50
//! for the population against the caster's worth) is negative, so the starting Manes and the ones
//! gifted by deaths stayed weak (2+1) army units all game. The AI walks lone Manes to the nearest
//! city that is no full outpost (it would gain nobody) and adds there those the city's garrison
//! does not need (`units::garrison_quota`, which rises with the danger around the city): the
//! owner's rule, civilizations use their unique mechanics (CLAUDE.md "AI changes").
//!
//! First tried in round 5 (commit f20b509) keeping only one other defender per city: fresh seeds
//! 5001-5064 (the 60 games where the Infernals appear) population +5.0 (t 2.23) but units -6.2
//! (t -2.77), alive 0.8 -> 0.7 (t -1.66), share -29 (t -0.68) -- the Manes were most of their army
//! (docs/AI_LOG.md); back since 2026-10-20 with the garrison quota.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::view::View;
use crate::Ai;

pub struct Infernal;

const SPELL: &str = "SPELL_ADD_TO_CITY";

fn is_manes(g: &Game, u: UnitId) -> bool {
    g.d.ty::<UnitClassType>("UNITCLASS_MANES").is_some_and(|mc| g.d.units[g.units[u].unit_type].unit_class_type == Some(mc))
}

/// Whether city `c`, where `u` stands, holds its garrison quota without `u`.
fn spare(g: &Game, v: &View, u: UnitId, c: CityId) -> bool {
    let here = g.city_plot(c);
    let others = g.map.plots[here].units.iter().filter(|&&o| o != u && g.units[o].owner == v.p && g.unit_can_defend(o, Some(here))).count() as i32;
    others >= crate::units::garrison_quota(g, v, c)
}

/// The nearest city of ours that can take a citizen, on the landmass of `from` (none is walked to
/// overseas) and with a way there for group `grp`, which stands on `from`.
fn nearest_with_room(g: &Game, p: PlayerId, grp: GroupId, from: PlotIdx) -> Option<PlotIdx> {
    let (x, y) = g.map.xy(from);
    let area = g.map.plots[from].area;
    let room = |c: CityId| !g.city_outpost_full(c) && g.map.plots[g.city_plot(c)].area == area;
    let mut cities: Vec<(i32, CityId)> = g.players[p].cities.iter().copied().filter(|&c| room(c)).map(|c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c)).collect();
    cities.sort();
    cities.into_iter().map(|(_, c)| g.city_plot(c)).find(|&q| crate::naval::has_way(g, grp, q))
}

impl CivPlay for Infernal {
    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        let p = v.p;
        let Some(spell) = g.d.ty::<SpellType>(SPELL) else { return };
        for u in g.players[p].units.clone() {
            if !g.units.contains(u) || !is_manes(g, u) || !g.unit_can_cast(u, spell, false) {
                continue;
            }
            let here = g.unit_plot(u);
            let Some(c) = g.map.plots[here].plot_city.filter(|&c| g.cities[c].owner == p) else { continue };
            if !spare(g, v, u, c) {
                continue;
            }
            crate::trace!(g, p, "Manes added to city at {:?}", g.map.xy(here));
            crate::magic::cast(g, u, spell, "civ", 0);
        }
    }

    fn unit(&self, _ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        if !is_manes(g, head) || g.groups[grp].units.len() != 1 {
            return false;
        }
        let here = g.unit_plot(head);
        let room = nearest_with_room(g, v.p, grp, here);
        let to = match g.map.plots[here].plot_city.filter(|&c| g.cities[c].owner == v.p) {
            // A full outpost gains nobody: a Manes its garrison can spare walks on.
            Some(c) if room.is_some() && g.city_outpost_full(c) && spare(g, v, head, c) => room,
            Some(_) => return false,
            None => room.or_else(|| crate::units::city_with_a_way(g, grp, here).map(|(q, _)| q)),
        };
        let Some(to) = to else { return false };
        crate::units::move_to(g, grp, to, 0);
        if crate::units::alive(g, grp) && g.group_ready_to_move(grp, false) {
            crate::units::skip(g, grp);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{one_landmass_game_with, remove_guards};

    /// A lone Manes walks to a city it has a way to, past a nearer one behind mountains we have not seen.
    #[test]
    fn a_manes_walks_to_a_city_it_has_a_way_to() {
        for wall in [false, true] {
            let mut g = one_landmass_game_with(5, &["CIVILIZATION_INFERNAL"]);
            let p = PlayerId(0);
            g.players[p].turn_active = true;
            g.player_init_city(p, 11, 5, true, true);
            g.player_init_city(p, 3, 5, true, true);
            let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_MANES"), 8, 5, None, None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, p, 9);
            }
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, p);
            assert!(Infernal.unit(&Ai::default(), &mut g, &mut v, grp, u));
            assert_eq!(g.units[u].x, if wall { 7 } else { 9 }, "mountains: {wall}");
        }
    }

    /// A lone Manes walks past a full outpost to a city that can take it, and one standing in such
    /// an outpost walks on once the garrison can spare it.
    #[test]
    fn a_manes_passes_a_full_outpost_by() {
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_INFERNAL"]);
        let d = g.d;
        let p = PlayerId(0);
        g.players[p].turn_active = true;
        let city = g.player_init_city(p, 4, 5, true, true);
        let outpost = g.player_init_city(p, 10, 5, true, true);
        g.cities[outpost].outpost = true;
        g.city_set_population(outpost, d.defines.outpost_max_pop);
        remove_guards(&mut g);
        assert!(g.city_outpost_full(outpost) && !g.city_outpost_full(city));
        let (manes, warrior) = (d.t::<UnitType>("UNIT_MANES"), d.t::<UnitType>("UNIT_WARRIOR"));
        let orders = |g: &mut Game, u: UnitId| {
            let mut v = View::new(g, p);
            let grp = g.units[u].group.unwrap();
            Infernal.unit(&Ai::default(), g, &mut v, grp, u)
        };

        // Nearer to the outpost (2 tiles) than to the city (4).
        let walker = g.player_init_unit(p, manes, 8, 5, None, None);
        assert!(orders(&mut g, walker));
        assert_eq!(g.units[walker].x, 7, "towards the city");

        let held = g.player_init_unit(p, manes, 10, 5, None, None);
        assert!(!orders(&mut g, held), "the outpost's only defender");
        for _ in 0..6 {
            g.player_init_unit(p, warrior, 10, 5, None, None);
        }
        assert!(orders(&mut g, held));
        assert_eq!(g.units[held].x, 9, "towards the city");
    }
}
