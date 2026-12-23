//! Clan of Embers.
//!
//! - **Warrens** (`BUILDING_WARRENS`, Masonry, 180 hammers): every unit finished in the city that
//!   is not a world, national, siege or naval combat unit gets a free copy (`ev_unit_built`;
//!   settlers, workers and Work Boats too). Its effect is in the rules' code, not the data, so the data's estimate is 0 and
//!   it was never built; `code_effects` values it (the copies are worth the share of the city's
//!   production that goes into units). It was this module's until the table took it, so
//!   `FFH_AI_CIV_OFF` does not turn it off.
//! - **Rantine** (hero) can cast Convert City in a barbarian city whose barbarian units are no
//!   stronger than him (base strength): the city becomes ours, without war. The Clan is at peace
//!   with the barbarians (`TRAIT_BARBARIAN`), so its armies never go there; [`ClanOfEmbers::unit`]
//!   walks Rantine to the nearest such city while no civ war needs him. Converting a True Wonder
//!   stronghold consumes him, so he takes one only when no plain barbarian city is in reach.
//! - **For the Horde** (world spell, barbarian player with 60+ units): half the barbarian orcs
//!   become ours where they stand. Cast at war or while preparing one, when the units have a war
//!   to fight ([`ClanOfEmbers::spell_value`]).
//! - **Shamans** (the Clan's Adept, no Mage Guild needed): the Clan keeps casters,
//!   [`super::unique_casters`], the owner's rule that civilizations use their unique units.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::Choice;
use crate::reach::Reached;
use crate::units::{alive, hold, move_to};
use crate::view::View;
use crate::Ai;

pub struct ClanOfEmbers;

impl CivPlay for ClanOfEmbers {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_IRON_WORKING"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        super::unique_casters(g, c, threat)
    }

    fn spell_value(&self, g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
        // Convert City in a stronghold consumes Rantine: only [`rantine`] decides that, never
        // the generic casting (where its AI weight of 1000 would cast it wherever he stands).
        if g.d.spells[spell].base.type_ == "SPELL_CONVERT_CITY_RANTINE" {
            return if stronghold_at(g, g.unit_plot(u)) { 0 } else { value };
        }
        if g.d.spells[spell].base.type_ != "SPELL_FOR_THE_HORDE" {
            return value;
        }
        // The converted orcs are worth most with a war to fight; at peace they cost unit support.
        let p = g.units[u].owner;
        let team = g.players[p].team;
        let barb = g.barbarian_team();
        let war = g.teams.keys().any(|t| t != team && t != barb && g.teams[t].alive_count > 0 && g.at_war(team, t));
        if war || crate::diplomacy::preparing_target(g, team).is_some() {
            value
        } else {
            0
        }
    }

    fn unit(&self, _ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        if g.d.units[g.units[head].unit_type].base.type_ != "UNIT_RANTINE" {
            return false;
        }
        rantine(g, v, grp, head)
    }
}

/// Whether the city on plot `q` is a True Wonder stronghold (a barbarian city holding a True
/// Wonder): converting it consumes Rantine.
fn stronghold_at(g: &Game, q: PlotIdx) -> bool {
    g.map.plots[q].plot_city.is_some_and(|c| g.cities.contains(c) && g.city_is_stronghold(c))
}

/// Rantine's target among `reach` (nearest first): a barbarian city revealed to `team` whose
/// visible barbarian units rate no higher than `strength`. The nearest that is not a True Wonder
/// stronghold; a stronghold, which consumes him (docs/CARDS.md, section 1), only when no such
/// plain city is in reach (a default, not measured).
pub(crate) fn rantine_target(g: &Game, team: TeamId, strength: i32, reach: &[Reached]) -> Option<Reached> {
    let barb = g.barbarian_player();
    let convertible = |r: &&Reached| {
        let q = r.plot;
        let pl = &g.map.plots[q];
        g.plot_is_city(q, false, None)
            && pl.owner == Some(barb)
            && pl.revealed[team]
            && pl.units.iter().all(|&o| g.units[o].owner != barb || !g.plot_is_visible(q, team) || g.unit_rating(o) <= strength)
    };
    let mut cities = reach.iter().filter(convertible);
    let first = cities.clone().next().copied();
    cities.find(|r| !stronghold_at(g, r.plot)).copied().or(first)
}

/// [`rantine_target`] within 15 turns of Rantine (`u`, of group `grp`), of the cities he has a way to:
/// the flood crosses unknown land the rules may refuse, and he would choose a city behind it every turn.
fn rantine_goal(g: &Game, v: &mut View, grp: GroupId, u: UnitId) -> Option<Reached> {
    let mut reach = v.flood.run(g, u, 15, false);
    loop {
        let r = rantine_target(g, v.team, g.unit_rating(u), &reach)?;
        if crate::naval::has_way(g, grp, r.plot) {
            return Some(r);
        }
        reach.retain(|x| x.plot != r.plot);
    }
}

/// Rantine: to the nearest barbarian city he can convert, and cast there; plain barbarian cities
/// first, a True Wonder stronghold (which consumes him) only when none is in reach
/// ([`rantine_goal`]; a default, not measured). He travels only while no civ is at war with us
/// (his place is then with the army) and he is healthy.
fn rantine(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let Some(spell) = g.d.ty::<SpellType>("SPELL_CONVERT_CITY_RANTINE") else { return false };
    if g.unit_can_cast(u, spell, false) {
        let here = g.unit_plot(u);
        let stronghold = stronghold_at(g, here);
        // In a stronghold he casts only when no plain barbarian city he can convert is in reach.
        let plain_elsewhere = stronghold && rantine_goal(g, v, grp, u).is_some_and(|r| !stronghold_at(g, r.plot));
        if !plain_elsewhere {
            crate::trace!(g, p, "rantine: convert city at {:?}", g.map.xy(here));
            g.tel_cast_reason(u, "rantine_convert", stronghold as i64);
            g.unit_cast(u, spell);
            if alive(g, grp) && g.group_ready_to_move(grp, true) {
                hold(g, grp);
            }
            return true;
        }
    }
    let barb = g.barbarian_player();
    if !v.civ_enemies.is_empty() || g.at_war(v.team, g.players[barb].team) || g.units[u].damage > 20 {
        return false;
    }
    let Some(r) = rantine_goal(g, v, grp, u) else { return false };
    crate::trace!(g, p, "rantine at {:?}: to barbarian city {:?} ({} turns)", g.map.xy(g.unit_plot(u)), g.map.xy(r.plot), r.turns);
    move_to(g, grp, r.plot, 0);
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == r.plot && g.unit_can_cast(u, spell, false) {
        crate::trace!(g, p, "rantine: convert city at {:?}", g.map.xy(r.plot));
        let stronghold = stronghold_at(g, r.plot);
        g.tel_cast_reason(u, "rantine_convert", stronghold as i64);
        g.unit_cast(u, spell);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        hold(g, grp);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rantine sets out only for a city he has a way to: behind mountains we have not seen, he has his
    /// other work.
    #[test]
    fn rantine_without_a_way_does_not_set_out() {
        for wall in [false, true] {
            let mut g = crate::testkit::one_landmass_game(7);
            let us = PlayerId(0);
            g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
            let (b, team, barb_team) = (g.barbarian_player(), g.players[us].team, g.barbarian_team());
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(b, 12, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            g.teams[team].barbarian_ally = true;
            if g.at_war(team, barb_team) {
                g.team_make_peace(team, barb_team, false);
            }
            g.players[us].turn_active = true;
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_RANTINE"), 8, 5, None, None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, us, 10);
            }
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, us);
            assert_eq!(rantine(&mut g, &mut v, grp, u), !wall, "mountains: {wall}");
            assert_eq!(g.units[u].x > 8, !wall);
        }
    }

    /// Rantine heads for a plain barbarian city before a nearer stronghold, and for the
    /// stronghold when it is the only convertible city in reach.
    #[test]
    fn rantine_prefers_a_plain_barbarian_city_to_a_stronghold() {
        let mut g = crate::testkit::one_landmass_game(7);
        let d = g.d;
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let b = g.barbarian_player();
        let team = g.players[PlayerId(0)].team;
        let strong = g.player_init_city(b, 6, 5, true, true);
        let plain = g.player_init_city(b, 12, 5, true, true);
        let wonder = d.techs.keys().find(|&t| ffh_core::deck::is_true_wonder(d, t)).unwrap();
        g.cities[strong].wonder = Some(wonder);
        assert!(g.city_is_stronghold(strong) && !g.city_is_stronghold(plain));
        let (sp, pp) = (g.city_plot(strong), g.city_plot(plain));
        g.map.plots[sp].revealed[team] = true;
        g.map.plots[pp].revealed[team] = true;
        let near = Reached { plot: sp, turns: 1 };
        let far = Reached { plot: pp, turns: 4 };

        let t = rantine_target(&g, team, i32::MAX, &[near, far]).expect("a target");
        assert_eq!(t.plot, pp, "the plain city first");
        let t = rantine_target(&g, team, i32::MAX, &[near]).expect("a target");
        assert_eq!(t.plot, sp, "the stronghold when it is the only one");
        // Unrevealed cities are not targets.
        g.map.plots[pp].revealed[team] = false;
        let t = rantine_target(&g, team, i32::MAX, &[near, far]).expect("a target");
        assert_eq!(t.plot, sp);

        // The generic casting never spends him on a stronghold: Convert City is worth nothing
        // there, and its usual value in a plain barbarian city. (At peace with the barbarians,
        // as the Clan is, so standing in their cities takes nothing.)
        let barb_team = g.barbarian_team();
        g.teams[team].barbarian_ally = true;
        if g.at_war(team, barb_team) {
            g.team_make_peace(team, barb_team, false);
        }
        let spell = d.t::<SpellType>("SPELL_CONVERT_CITY_RANTINE");
        let rantine = d.t::<UnitType>("UNIT_RANTINE");
        let in_strong = g.player_init_unit(PlayerId(0), rantine, 6, 5, None, None);
        let in_plain = g.player_init_unit(PlayerId(0), rantine, 12, 5, None, None);
        assert_eq!(g.cities[strong].owner, b);
        assert_eq!(g.cities[plain].owner, b);
        assert_eq!(ClanOfEmbers.spell_value(&g, in_strong, spell, 50), 0);
        assert_eq!(ClanOfEmbers.spell_value(&g, in_plain, spell, 50), 50);
    }
}
