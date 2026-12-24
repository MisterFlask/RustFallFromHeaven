//! A religion of betrayal as the AI's state religion (the Council of Esus; `ffh_core::council`),
//! hung on the religion's flags: its follower raids (its raid wars are deniable), and sends an
//! agent, one at a time, to spread the religion to the cities of the civilizations around it,
//! whose guards then desert to it. The estimates of an attack read the rules' deserters
//! (`combat_sim::visible_defenders`, `Game::engage_defenders`).

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::defs::MOVE_NO_ENEMY_TERRITORY;
use ffh_data::*;

use crate::ext::Override;
use crate::view::View;

/// How far an agent travels, in turns.
const AGENT_TURNS: i32 = 12;
/// The dearest spread an agent sets out for, in gold.
const AGENT_PRICE: i32 = 200;

/// A follower whose raid wars are deniable declares them (`ext::raid_wars`).
pub(crate) fn raid_wars(g: &Game, p: PlayerId) -> Option<Override<bool>> {
    g.player_get_state_religion(p).is_some_and(|r| g.d.religions[r].deniable_raids).then_some(Override::new(true, "deniable"))
}

/// Whether unit `u` can be spared as an agent: a unit of religion `r` that is no hero, leader's
/// or civilian unit, holds no city and stands in no army.
fn agent(g: &Game, u: UnitId, r: ReligionType) -> bool {
    let unit = &g.units[u];
    unit.religion == Some(r)
        && unit.army.is_none()
        && g.unit_can_fight(u)
        && !crate::units::city_guard(g, u)
        && unit.ai_type != Some(UnitAIType::UNITAI_HERO)
        && unit.group.is_some_and(|grp| g.groups[grp].units.len() == 1 && g.group_ready_to_move(grp, false))
}

/// The turn's agent (before the units move): the unit nearest a foreign city the religion may
/// enter goes there, and waits in it until the treasury covers the spread (the AI seldom holds the
/// price in advance: of 3700 turns of followers in 24 games, a treasury asked for before setting
/// out stopped 80%).
pub(crate) fn turn(g: &mut Game, v: &mut View) {
    let p = v.p;
    let Some(r) = g.player_betrayal_religion(p) else { return };
    let Some(spell) = g.d.spells.keys().find(|&s| g.d.spells[s].spread_religion == Some(r)) else { return };
    // (Each foreign city that has it makes the next dearer: the price of the next one.)
    let team = g.players[p].team;
    let held = g.cities.iter().filter(|(c, city)| g.city_team(*c) != team && city.has_religion[r]).count() as i32;
    let price = g.player_spell_gold_cost(p, spell) + held * g.d.defines.betrayal_spread_cost;
    if price > AGENT_PRICE || crate::production::financial_trouble(g, p) {
        return;
    }
    let goals: Vec<(PlotIdx, CityId)> = g
        .civ_player_ids()
        .filter(|&q| g.players[q].alive)
        .flat_map(|q| g.players[q].cities.iter().copied())
        .filter(|&c| crate::units::abroad_city(g, p, c, r) && !g.teams[g.city_team(c)].vassal[team])
        .map(|c| (g.city_plot(c), c))
        .collect();
    if goals.is_empty() {
        return;
    }
    let mut best: Option<(i32, UnitId, PlotIdx)> = None;
    for u in g.players[p].units.clone() {
        if !agent(g, u, r) {
            continue;
        }
        let found = v.flood.run(g, u, AGENT_TURNS, false).iter().filter(|x| goals.iter().any(|&(q, _)| q == x.plot)).map(|x| (x.turns, x.plot)).min();
        if let Some((turns, q)) = found {
            if best.map_or(true, |(t, bu, _)| (turns, u) < (t, bu)) {
                best = Some((turns, u, q));
            }
        }
    }
    let Some((_, u, goal)) = best else { return };
    let Some(grp) = g.units[u].group else { return };
    if g.unit_plot(u) != goal {
        crate::trace!(g, p, "agent {} at {:?} -> {:?}", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(g.unit_plot(u)), g.map.xy(goal));
        crate::units::move_to(g, grp, goal, MOVE_NO_ENEMY_TERRITORY);
    }
    if g.units.contains(u) && g.unit_plot(u) == goal && g.unit_can_cast(u, spell, false) {
        g.tel_decision(p, "agent", "spreads", "", price as i64, String::new);
        g.unit_cast(u, spell);
    }
    if crate::units::alive(g, grp) && g.group_ready_to_move(grp, false) {
        crate::units::skip(g, grp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    /// A follower at peace sends its spare unit of the religion to a neighbour's city and spreads
    /// it there; with an empty treasury it does not.
    #[test]
    fn an_agent_spreads_the_council_to_a_neighbours_city() {
        for (gold, spreads) in [(500, true), (20, false)] {
            let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let d = g.d;
            let (us, them) = (PlayerId(0), PlayerId(1));
            let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
            g.player_change_state_religion_count(us, 1);
            g.player_set_last_state_religion(us, Some(esus));
            g.player_init_city(us, 5, 5, true, true);
            let theirs = g.player_init_city(them, 12, 5, true, true);
            let (a, b) = (g.players[us].team, g.players[them].team);
            g.team_meet(a, b, false);
            g.team_set_open_borders(a, b, true);
            g.team_set_open_borders(b, a, true);
            g.players[us].gold = gold;
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.units[u].religion = Some(esus);
            let mut v = View::new(&g, us);
            turn(&mut g, &mut v);
            assert_eq!(g.cities[theirs].has_religion[esus], spreads, "{gold} gold");
        }
    }

    /// A follower declares raid wars whatever its leader's traits.
    #[test]
    fn a_follower_of_the_council_raids() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_ELOHIM"]);
        let us = PlayerId(0);
        assert!(raid_wars(&g, us).is_none());
        g.player_change_state_religion_count(us, 1);
        g.player_set_last_state_religion(us, Some(g.d.t("RELIGION_COUNCIL_OF_ESUS")));
        assert_eq!(raid_wars(&g, us), Some(Override::new(true, "deniable")));
    }
}
