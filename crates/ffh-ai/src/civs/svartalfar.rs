//! Svartalfar. Their `MaintainFeatures` keeps the forest under every improvement they build on
//! their own land (`CvPlot::setImprovementType` with FfH's check), and workers only build there,
//! so they never clear forest. Veil of Night stays with the generic play (cast the first turn the
//! AI-only gate opens): never casting it measured worse (win 20% -> 10%, docs/AI_LOG.md). They keep
//! casters so their Illusionists (Mages upgraded from level-4 Adepts) come:
//! [`super::unique_casters`], the owner's rule that civilizations use their unique units.
//!
//! **Kidnap** (FfH kept it from its AI, `bAllowAI` 0, `unflagged.rs`): a recon unit inside a rival
//! city takes one of the great people settled there (success: its strength x 8 %, at most 95);
//! failing, it dies or is sent home and war breaks out with the city's owner. [`kidnap`] sends
//! a lone recon unit of strength 4 or more (a Hunter's 32% and up) into a city with great people
//! settled, and casts there: a city of the team we prepare a war against, once that war is near
//! (our army two thirds of what the declaration waits for, `diplomacy::army_needed_for_war`, or 25
//! turns of preparation: it is coming anyway); else, with no war on or prepared, of a team no
//! stronger than us, whose war we can bear ([`kidnap_target`]). [`kidnapper`] trains the strongest
//! recon unit for it when we have none. It is rare all the same: in 47 games the AIs settled 40 of
//! the 1,343 great people they made.

use ffh_core::ffh::spells_a::KIDNAP_TARGETS;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::Choice;
use crate::units::{alive, hold, move_to};
use crate::view::View;
use crate::Ai;

pub struct Svartalfar;

impl CivPlay for Svartalfar {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { early_military: Some("TECH_HUNTING"), religion: Some("TECH_WAY_OF_THE_FORESTS"), beelines: vec!["TECH_POISONS", "TECH_ANIMAL_HANDLING"] }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        super::unique_casters(g, c, threat).or_else(|| kidnapper(g, c, threat))
    }

    fn unit(&self, _ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        kidnap(g, v, grp, head)
    }
}

/// The great people settled in city `c` that a Kidnap could take.
fn settled_great_people(g: &Game, c: CityId) -> i32 {
    KIDNAP_TARGETS.iter().filter_map(|&(s, _)| g.d.ty::<SpecialistType>(s)).map(|s| g.cities[c].free_specialist_count[s].max(0)).sum()
}

/// Kidnappers need this much base strength (x 8 = the success chance in percent).
const MIN_ATTACK: i32 = 40;

/// The team to Kidnap from (see the module doc), one with great people settled in a city we have
/// revealed: the team whose war we prepare, once that war is near; else, with no war on or
/// prepared, the weakest of the teams no stronger than us (not a vassal, nor our master).
fn kidnap_target(g: &Game, p: PlayerId) -> Option<TeamId> {
    let team = g.players[p].team;
    let holds = |t: TeamId| {
        g.player_ids().any(|o| g.players[o].alive && g.players[o].team == t && g.players[o].cities.iter().any(|&c| g.map.plots[g.city_plot(c)].revealed[team] && settled_great_people(g, c) > 0))
    };
    if let Some(target) = crate::diplomacy::preparing_target(g, team) {
        let near = crate::diplomacy::army_size(g, p) * 3 >= crate::diplomacy::army_needed_for_war(g, p, target) * 2 || g.teams[team].ai_war_plan_state_counter[target] >= 25;
        return (near && holds(target)).then_some(target);
    }
    if super::world_spell::war_or_preparing(g, p) || g.team_is_a_vassal(team) {
        return None;
    }
    let ours = g.team_get_power(team, true);
    g.teams
        .keys()
        .filter(|&t| t != team && t != g.barbarian_team() && g.teams[t].alive_count > 0 && !g.team_is_a_vassal(t) && holds(t))
        .map(|t| (g.team_get_power(t, true), t))
        .filter(|&(theirs, _)| theirs <= ours)
        .min()
        .map(|(_, t)| t)
}

/// The strongest recon unit we can train, for a Kidnap, when there is a [`kidnap_target`] and no
/// recon unit of ours is strong enough; from the most productive of our cities that can train one
/// (the Hunter and its like need a Hunting Lodge).
fn kidnapper(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let d = g.d;
    let p = g.cities[c].owner;
    if threat > 0 || kidnap_target(g, p).is_none() {
        return None;
    }
    let recon = d.ty::<UnitCombatType>("UNITCOMBAT_RECON")?;
    if g.players[p].units.iter().any(|&u| g.unit_get_unit_combat_type(u) == Some(recon) && g.unit_attack_rating(u) >= MIN_ATTACK) {
        return None;
    }
    let recruit = |o: CityId| {
        d.units
            .keys()
            .filter(|&u| d.units[u].unit_combat_type == Some(recon) && d.units[u].attack_rating() >= MIN_ATTACK && g.city_can_train(o, u, false, false, false, false))
            .max_by_key(|&u| (d.units[u].attack_rating(), std::cmp::Reverse(u)))
    };
    let u = recruit(c)?;
    let best = g.players[p].cities.iter().copied().filter(|&o| recruit(o).is_some()).max_by_key(|&o| (g.city_yield_rate(o, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(o)));
    if best != Some(c) {
        return None;
    }
    crate::trace!(g, p, "{}: {} to kidnap", g.cities[c].name, d.units[u].base.type_);
    Some(Choice::Train(u, UnitAIType::UNITAI_EXPLORE))
}

/// Kidnap from a city of [`kidnap_target`]'s (see the module doc). True if the unit got orders.
fn kidnap(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let d = g.d;
    let p = v.p;
    let Some(spell) = d.ty::<SpellType>("SPELL_KIDNAP") else { return false };
    let recon = d.ty::<UnitCombatType>("UNITCOMBAT_RECON");
    if recon.is_none() || g.unit_get_unit_combat_type(u) != recon || g.groups[grp].units.len() != 1 || g.unit_attack_rating(u) < MIN_ATTACK {
        return false;
    }
    let Some(target) = kidnap_target(g, p) else { return false };
    let target_city = |g: &Game, q: PlotIdx| g.map.plots[q].plot_city.is_some_and(|c| g.players[g.cities[c].owner].team == target && settled_great_people(g, c) > 0);
    let here = g.unit_plot(u);
    if target_city(g, here) && g.unit_can_cast(u, spell, false) {
        crate::trace!(g, p, "kidnap in {} (team {:?}, settled great people)", g.cities[g.map.plots[here].plot_city.unwrap()].name, target);
        g.unit_cast(u, spell);
        return true;
    }
    let reach = v.flood.run(g, u, 10, false);
    let Some(r) = reach.iter().find(|r| g.map.plots[r.plot].revealed[v.team] && target_city(g, r.plot) && crate::naval::has_way(g, grp, r.plot)).copied() else { return false };
    crate::trace!(g, p, "kidnapper at {:?}: to {:?} ({} turns)", g.map.xy(here), g.map.xy(r.plot), r.turns);
    move_to(g, grp, r.plot, 0);
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == r.plot && g.unit_can_cast(u, spell, false) {
        crate::trace!(g, p, "kidnap on arrival (team {:?})", target);
        g.unit_cast(u, spell);
    }
    if alive(g, grp) && g.units.contains(u) && g.group_ready_to_move(grp, true) {
        hold(g, grp);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    /// At peace with no war prepared, the target is a team no stronger than us with great people
    /// settled in a city we have revealed.
    #[test]
    fn a_weaker_neighbour_is_a_target_at_peace() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_SVARTALFAR", "CIVILIZATION_MALAKIM"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        g.player_found(them, 12, 5);
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        let theirs = g.players[them].cities[0];
        let plot = g.city_plot(theirs);
        let shadow = d.t::<UnitType>("UNIT_SHADOW");
        for _ in 0..6 {
            g.player_init_unit(us, shadow, 4, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
        }
        assert!(g.team_get_power(t1, true) <= g.team_get_power(t0, true));
        g.plot_set_revealed(plot, t0, true, false, None, false);
        assert_eq!(kidnap_target(&g, us), None, "nobody settled there");
        g.city_change_free_specialist_count(theirs, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 1);
        assert_eq!(kidnap_target(&g, us), Some(t1));
        for _ in 0..12 {
            g.player_init_unit(them, shadow, 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        assert!(g.team_get_power(t1, true) > g.team_get_power(t0, true));
        assert_eq!(kidnap_target(&g, us), None, "a stronger team's war is not worth it");
    }

    /// The kidnapper comes from the city with the Hunting Lodge, though another city makes more.
    #[test]
    fn the_kidnapper_is_trained_where_the_lodge_is() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_SVARTALFAR", "CIVILIZATION_MALAKIM"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let top = g.player_init_city(us, 4, 5, true, true);
        let lodge = g.player_init_city(us, 7, 7, true, true);
        let theirs = g.player_init_city(them, 14, 5, true, true);
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        for _ in 0..12 {
            g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, None, None);
        }
        g.plot_set_revealed(g.city_plot(theirs), t0, true, false, None, false);
        g.city_change_free_specialist_count(theirs, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 1);
        assert_eq!(kidnap_target(&g, us), Some(t1));
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_HUNTING"), true, Some(us), false, false);
        g.city_set_num_real_building(lodge, d.t::<BuildingType>("BUILDING_HUNTING_LODGE"), 1);
        g.city_change_base_yield_rate(top, YieldType::YIELD_PRODUCTION, 50);
        assert!(g.city_yield_rate(top, YieldType::YIELD_PRODUCTION) > g.city_yield_rate(lodge, YieldType::YIELD_PRODUCTION));
        assert_eq!(kidnapper(&g, top, 0), None, "no recon unit to train there");
        assert!(matches!(kidnapper(&g, lodge, 0), Some(Choice::Train(..))));
    }

    /// The kidnapper sets out only for a city it has a way to: behind mountains we have not seen, it has
    /// its other work.
    #[test]
    fn a_shadow_without_a_way_does_not_set_out_to_kidnap() {
        let d = ffh_data::global();
        for wall in [false, true] {
            let mut g = one_landmass_game_with(5, &["CIVILIZATION_SVARTALFAR", "CIVILIZATION_MALAKIM"]);
            let (us, them) = (PlayerId(0), PlayerId(1));
            g.player_found(us, 4, 5);
            g.player_found(them, 13, 5);
            let theirs = g.players[them].cities[0];
            g.city_change_free_specialist_count(theirs, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 1);
            let (t0, t1) = (g.players[us].team, g.players[them].team);
            g.teams[t0].open_borders[t1] = true;
            g.teams[t1].open_borders[t0] = true;
            g.team_ai_set_war_plan(t0, t1, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), true);
            g.teams[t0].ai_war_plan_state_counter[t1] = 30;
            g.players[us].turn_active = true;
            let shadow = g.player_init_unit(us, d.t::<UnitType>("UNIT_SHADOW"), 8, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, us, 10);
            }
            assert_eq!(kidnap_target(&g, us), Some(t1));
            let mut v = View::new(&g, us);
            let grp = g.units[shadow].group.unwrap();
            assert_eq!(kidnap(&mut g, &mut v, grp, shadow), !wall, "mountains: {wall}");
            assert_eq!(g.units.get(shadow).map_or(true, |u| u.x > 8), !wall);
        }
    }

    /// A Shadow standing in a city of the team we prepare a war against, with a great scientist
    /// settled there, kidnaps: the scientist is ours, or the attempt failed and the war is on.
    #[test]
    fn a_shadow_kidnaps_as_the_war_opens() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_SVARTALFAR", "CIVILIZATION_MALAKIM"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        g.player_found(them, 12, 5);
        let theirs = g.players[them].cities[0];
        g.city_change_free_specialist_count(theirs, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 1);
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        g.team_ai_set_war_plan(t0, t1, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), true);
        g.teams[t0].ai_war_plan_state_counter[t1] = 30;
        let shadow = g.player_init_unit(us, d.t::<UnitType>("UNIT_SHADOW"), 12, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
        assert!(!g.at_war(t0, t1));
        let mut v = View::new(&g, us);
        let grp = g.units[shadow].group.unwrap();
        assert!(Svartalfar.unit(&Ai::default(), &mut g, &mut v, grp, shadow), "the shadow got its orders");
        let scientist = d.t::<UnitType>("UNIT_SCIENTIST");
        let taken = g.players[us].units.iter().any(|&u| g.units[u].unit_type == scientist);
        assert!(taken || g.at_war(t0, t1), "the kidnap was cast");
        assert_eq!(taken, g.cities[theirs].free_specialist_count[d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST")] == 0);
    }
}
