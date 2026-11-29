//! Raid wars (docs/RAIDS.md, section 13; docs/AI.md, "Raid wars"): a war with a flag in which no
//! city is attacked, entered, besieged or pillaged, and at most `RAID_WAR_SQUADS` squads of each
//! side stand on the other's land at a turn's end (more makes it a war).
//!
//! What the AI does with one:
//! - **Nothing forbidden is ordered.** A raid enemy's cities are no campaign target, no hunt
//!   target, no opportune capture; its land holds no hunt target (`military::find_targets`).
//! - **No stack crosses the cap by accident.** The land of a team we are in a raid war with is
//!   closed to every group of ours that stands in squads: a move there is not made ([`off_limits`], read by `units::move_to` and the adjacent attacks),
//!   and a group found there at the start of its turn walks home ([`leave`]).

use ffh_core::game::Game;
use ffh_core::ids::*;

use crate::units::{alive, move_to_unchecked};
use crate::view::View;

/// Whether plot `q` is the land of a team in a raid war with team `team`.
pub(crate) fn raid_land(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    g.map.plots[q].owner.is_some_and(|o| g.team_in_raid_war(team, g.players[o].team))
}

/// Whether group `grp` holds a unit the cap counts: one that stands in squads, not of hidden
/// nationality.
fn counts(g: &Game, grp: GroupId) -> bool {
    g.groups[grp].units.iter().any(|&u| g.units.contains(u) && !g.unit_is_hidden_nationality(u) && g.unit_in_squads(u))
}

/// Whether plot `q` is closed to group `grp` of player `p`: a raid enemy's land, and the group
/// stands in squads.
pub(crate) fn off_limits(g: &Game, p: PlayerId, grp: GroupId, q: PlotIdx) -> bool {
    let team = g.players[p].team;
    raid_land(g, team, q) && alive(g, grp) && counts(g, grp)
}

/// A group of ours that stands in squads, found on a raid enemy's land at the start of its turn
/// (it was there when the raid was declared, or was pushed over): it walks to our nearest city.
/// True if it was ordered.
pub(crate) fn leave(g: &mut Game, v: &View, grp: GroupId, head: UnitId) -> bool {
    if v.barbarian || !alive(g, grp) || !g.units.contains(head) {
        return false;
    }
    let here = g.unit_plot(head);
    if !off_limits(g, v.p, grp, here) {
        return false;
    }
    let Some(c) = crate::units::nearest_city(g, v.p, here) else { return false };
    crate::trace!(g, v.p, "raid war: group {:?} leaves the raid enemy's land at {:?} for {}", grp, g.map.xy(here), g.d.text.name(&g.cities[c].name));
    g.tel_decision(v.p, "raid_war", "leave", "off_limits", 1, String::new);
    let to = g.city_plot(c);
    move_to_unchecked(g, grp, to, 0);
    finish(g, grp);
    true
}

fn finish(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_data::*;

    /// Player 0's city on (3, 5) and player 1's on (12, 5) of the testkit's landmass, in a raid
    /// war declared by player 0; player 1 owns every plot within 2 of its city.
    fn raid_war_game() -> Game {
        let mut g = crate::testkit::one_landmass_game(7);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p0, 3, 5, true, true);
        g.player_init_city(p1, 12, 5, true, true);
        for q in g.map.plot_ids() {
            if g.map.plots[q].plot_city.is_none() {
                let (x, y) = g.map.xy(q);
                let near = (x - 12).abs() <= 2 && (y - 5).abs() <= 2;
                g.plot_set_owner(q, if near { Some(p1) } else { None }, false, false);
            }
        }
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_raid(t0, t1, false);
        g.players[p0].turn_active = true;
        g
    }

    fn stack(g: &mut Game, x: i32, y: i32) -> (GroupId, UnitId) {
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let u = g.player_init_unit(PlayerId(0), t, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        (g.units[u].group.unwrap(), u)
    }

    #[test]
    fn a_raid_enemys_land_is_closed_and_a_stack_on_it_leaves() {
        let mut g = raid_war_game();
        let (grp, u) = stack(&mut g, 7, 5);
        let theirs = g.map.plot_xy(10, 5).unwrap();
        assert!(off_limits(&g, PlayerId(0), grp, theirs));
        assert!(!off_limits(&g, PlayerId(0), grp, g.map.plot_xy(7, 6).unwrap()));
        crate::units::move_to(&mut g, grp, theirs, 0);
        assert_eq!(g.map.xy(g.unit_plot(u)), (7, 5), "no move onto the raid enemy's land");
        // A stack found there walks home.
        let (grp2, u2) = stack(&mut g, 10, 6);
        let v = View::header(&g, PlayerId(0));
        assert!(leave(&mut g, &v, grp2, u2));
        assert!(!raid_land(&g, g.players[PlayerId(0)].team, g.unit_plot(u2)) || g.groups[g.units[u2].group.unwrap()].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO));
        // A civilian may go.
        let w = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_WORKER"), 7, 4, None, None);
        assert!(!off_limits(&g, PlayerId(0), g.units[w].group.unwrap(), theirs));
    }

    #[test]
    fn a_raid_enemys_cities_are_no_campaign_target() {
        let g = raid_war_game();
        // A raid war is no war the campaign plans for, on either side.
        assert!(!crate::campaign::candidates_war(&g, PlayerId(0)));
        assert!(!crate::campaign::candidates_war(&g, PlayerId(1)));
        let v = View::header(&g, PlayerId(0));
        assert_eq!(crate::military::war_target(&g, &v), None);
    }
}
