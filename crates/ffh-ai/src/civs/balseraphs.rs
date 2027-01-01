//! Balseraphs.
//!
//! - **Loki** (hero, enters any territory) can cast **Disrupt** in a city of another team: 0-2 of
//!   the owner's culture there is lost, and a city left with none becomes ours, without war (its
//!   owner's attitude drops by 4). The generic AI never took him into a foreign city.
//!   [`Balseraphs::unit`] sends him, at peace, to the nearest reachable city of a civ we are not at
//!   war with whose owner culture is low and grows by nothing (Disrupt drains one a turn on
//!   average, so a city producing culture never falls), and Disrupt is cast there. With no such
//!   city, and no war on or in preparation, he plays the largest city of a rival he comes to safely,
//!   where **Entertain** takes gold from its owner for us every turn ([`entertain`]). Otherwise he
//!   moves as a caster (`units::role_of`: he defends only): as an army unit he walked alone, and
//!   30 of 42 Lokis were killed.
//! - **Arena Battle** (the Arena, their Training Yard; FfH kept it from its AI, `bAllowAI` 0,
//!   `unflagged.rs`): a melee or recon unit or a slave in the city fights in the arena -- the city
//!   gets 3 turns of +1 happiness (`TEMP_HAPPY`); half the time the unit dies, else it gains 1-6
//!   experience (a slave becomes a Warrior). [`arena`] stages one in a city with an unhappy
//!   citizen and no games running, with a slave if one is there, else the cheapest melee or recon
//!   unit the garrison can spare (tier 1: arena fodder an expert would gamble; never a hero or a unit
//!   of a limited class: Loki is tier 1 too).
//! - **Freak Show** (+1 happiness, +2 culture, an artist's great-person point): cities cannot build
//!   it, a Freak gives its life for it ([`freak_show`]). At peace [`show_freak`] trains a Freak in
//!   a city without one, a city at a time.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::Choice;
use crate::units::{alive, hold, move_to};
use crate::view::View;
use crate::Ai;

pub struct Balseraphs;

impl CivPlay for Balseraphs {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_IRON_WORKING"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        show_freak(g, c, threat)
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        freak_show(g, v);
        arena(g, v);
    }

    fn unit(&self, _ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        if g.d.units[g.units[head].unit_type].base.type_ != "UNIT_LOKI" {
            return false;
        }
        loki(g, v, grp, head)
    }
}

/// A rival civ's city Loki can take with Disrupt: not ours, not at war with us, its owner's
/// culture there below what 20 turns of Disrupt drain (one a turn on average) and not growing. None
/// under No City Flipping From Culture: the city never changes hands (`spell_disrupt`).
fn disrupt_target(g: &Game, team: TeamId, c: CityId) -> bool {
    let owner = g.cities[c].owner;
    let t = g.players[owner].team;
    !g.is_option(GameOptionType::GAMEOPTION_NO_CITY_FLIPPING)
        && t != team
        && !g.player_is_barbarian(owner)
        && !g.at_war(team, t)
        && g.city_culture(c, owner) < 20
        && g.city_commerce_rate(c, CommerceType::COMMERCE_CULTURE) == 0
}

/// The gold a turn that Entertain takes from the owner of city `c` for team `team` (`spell_entertain`):
/// 0 in a city of our own team, a vassal of ours, an enemy, or the barbarians.
fn takings(g: &Game, team: TeamId, c: CityId) -> i32 {
    let owner = g.cities[c].owner;
    let t = g.players[owner].team;
    if t == team || g.teams[t].vassal[team] || g.player_is_barbarian(owner) || g.at_war(team, t) {
        return 0;
    }
    g.cities[c].population / 2 + 1
}

/// The turns over which a walk to another city to play in must pay.
const TOUR_TURNS: i32 = 30;

/// Loki, with nothing to Disrupt at peace, plays the rival city that pays most over the next
/// [`TOUR_TURNS`] turns, the walk (12 turns at most) taken off: Entertain there each turn. He goes by
/// sheltered steps (`magic::safe_step`), and only to a city no enemy we see can reach. False when there
/// is none.
fn entertain(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let Some(spell) = g.d.ty::<SpellType>("SPELL_ENTERTAIN") else { return false };
    let here = g.unit_plot(u);
    let mut found: Vec<(i32, PlotIdx)> = Vec::new();
    for r in v.flood.run(g, u, 12, false) {
        let plot = &g.map.plots[r.plot];
        let Some(c) = plot.plot_city.filter(|_| plot.revealed[v.team] && v.danger_at(r.plot) == 0) else { continue };
        let gold = takings(g, v.team, c);
        if gold > 0 {
            found.push((gold * (TOUR_TURNS - r.turns), r.plot));
        }
    }
    found.sort_by_key(|&(score, q)| (std::cmp::Reverse(score), q));
    let Some((goal, _, _)) = crate::units::first_with_a_way(g, grp, found.into_iter().map(|(_, q)| (q, ())).collect()) else { return false };
    if goal != here {
        let Some(step) = crate::magic::safe_step(g, v, u, goal) else { return false };
        crate::trace!(g, p, "loki at {:?}: to play in {:?}", g.map.xy(here), g.map.xy(goal));
        if step != here {
            move_to(g, grp, step, 0);
        }
    }
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == goal && g.unit_can_cast(u, spell, false) {
        let gold = g.map.plots[goal].plot_city.map_or(0, |c| takings(g, v.team, c));
        crate::trace!(g, p, "loki: entertains at {:?} for {} gold", g.map.xy(goal), gold);
        crate::magic::cast(g, u, spell, "loki_entertain", gold);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        hold(g, grp);
    }
    true
}

/// Loki: Disrupt in a target city; else to the nearest target at peace, else on tour (see the module
/// doc).
fn loki(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let Some(spell) = g.d.ty::<SpellType>("SPELL_DISRUPT") else { return false };
    let here = g.unit_plot(u);
    if let Some(c) = g.map.plots[here].plot_city.filter(|&c| disrupt_target(g, v.team, c)) {
        if g.unit_can_cast(u, spell, false) {
            crate::trace!(g, p, "loki: disrupt {} (culture {})", g.cities[c].name, g.city_culture(c, g.cities[c].owner));
            g.tel_cast_reason(u, "loki_disrupt", 0);
            g.unit_cast(u, spell);
            // A city taken is a new city (the old id is gone).
            crate::trace!(g, p, "loki: {}", if g.cities.contains(c) { "not yet" } else { "city taken" });
        }
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            hold(g, grp);
        }
        return true;
    }
    if !v.civ_enemies.is_empty() || g.units[u].damage > 20 {
        return false;
    }
    let reach = v.flood.run(g, u, 12, false);
    let target = reach.iter().find(|r| g.map.plots[r.plot].plot_city.is_some_and(|c| g.map.plots[r.plot].revealed[v.team] && disrupt_target(g, v.team, c)) && crate::naval::has_way(g, grp, r.plot));
    let Some(r) = target.copied() else {
        return !super::world_spell::war_or_preparing(g, p) && entertain(g, v, grp, u);
    };
    crate::trace!(g, p, "loki at {:?}: to {:?} ({} turns)", g.map.xy(here), g.map.xy(r.plot), r.turns);
    move_to(g, grp, r.plot, 0);
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == r.plot && g.unit_can_cast(u, spell, false) {
        g.tel_cast_reason(u, "loki_disrupt", 0);
        g.unit_cast(u, spell);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        hold(g, grp);
    }
    true
}

/// Arena Battle in each Arena city with an unhappy citizen and no games running (see the module
/// doc): a slave first, else a tier-1 melee or recon unit, no hero or limited one, the garrison can
/// spare.
fn arena(g: &mut Game, v: &View) {
    let d = g.d;
    let p = v.p;
    let (Some(spell), Some(arena)) = (d.ty::<SpellType>("SPELL_ARENA_BATTLE"), d.ty::<BuildingType>("BUILDING_ARENA")) else { return };
    let slave = d.ty::<UnitClassType>("UNITCLASS_SLAVE");
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.city_num_building(c, arena) == 0 || g.cities[c].happiness_timer > 0 {
            continue;
        }
        if g.city_happy_level(c) - g.city_unhappy_level(c, 0) >= 0 {
            continue;
        }
        let plot = g.city_plot(c);
        let ours: Vec<UnitId> = g.map.plots[plot].units.iter().copied().filter(|&u| g.units[u].owner == p && !g.units[u].has_casted).collect();
        let defenders = ours.iter().filter(|&&u| g.unit_can_defend(u, Some(plot))).count() as i32;
        let spare = defenders > crate::units::garrison_quota(g, v, c);
        let pick = ours
            .iter()
            .copied()
            .filter(|&u| g.unit_can_cast(u, spell, false))
            .filter(|&u| {
                let info = &d.units[g.units[u].unit_type];
                info.unit_class_type == slave || (info.tier <= 1 && !super::hero_or_limited(d, info) && (spare || !g.unit_can_defend(u, Some(plot))))
            })
            .min_by_key(|&u| (d.units[g.units[u].unit_type].unit_class_type != slave, d.units[g.units[u].unit_type].production_cost, u));
        let Some(u) = pick else { continue };
        crate::trace!(g, p, "{}: arena battle with {} (unhappy city)", g.cities[c].name, d.units[g.units[u].unit_type].base.type_);
        g.unit_cast(u, spell);
    }
}

/// The units of ours in city `c`'s plot that can build a Freak Show there now.
fn show_builders(g: &Game, p: PlayerId, c: CityId, show: BuildingType) -> Vec<UnitId> {
    let plot = g.city_plot(c);
    g.map.plots[plot].units.iter().copied().filter(|&u| g.units[u].owner == p && g.unit_can_construct(u, plot, Some(show), false)).collect()
}

/// Each of our cities without a Freak Show gets one from a Freak standing in it that its garrison
/// can spare.
fn freak_show(g: &mut Game, v: &View) {
    let p = v.p;
    let Some(show) = g.d.ty::<BuildingType>("BUILDING_FREAK_SHOW") else { return };
    for c in g.players[p].cities.clone() {
        let plot = g.city_plot(c);
        let defenders = g.map.plots[plot].units.iter().filter(|&&u| g.units[u].owner == p && g.unit_can_defend(u, Some(plot))).count() as i32;
        if defenders <= crate::units::garrison_quota(g, v, c) {
            continue;
        }
        // (The least experienced, as the arena's fodder.)
        let Some(u) = show_builders(g, p, c, show).into_iter().min_by_key(|&u| (g.units[u].level, g.units[u].experience, u)) else { continue };
        crate::trace!(g, p, "{}: a Freak opens the Freak Show", g.cities[c].name);
        g.unit_construct(u, Some(show));
    }
}

/// Most turns a city spends on a Freak for its show.
const SHOW_TURNS: i32 = 10;

/// A Freak for city `c`'s Freak Show: at peace, unthreatened and not broke, while no other city of
/// ours trains one and none stands ready in `c`.
fn show_freak(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let d = g.d;
    let p = g.cities[c].owner;
    let (freak, show) = (d.ty::<UnitType>("UNIT_FREAK")?, d.ty::<BuildingType>("BUILDING_FREAK_SHOW")?);
    if threat > 0 || g.city_num_building(c, show) > 0 || super::world_spell::war_or_preparing(g, p) || crate::production::financial_trouble(g, p) {
        return None;
    }
    let class = d.units[freak].unit_class_type?;
    if g.team_get_unit_class_making(g.players[p].team, class) > 0 || !show_builders(g, p, c, show).is_empty() {
        return None;
    }
    if !g.city_can_train(c, freak, false, false, false, false) || g.city_production_turns_left_unit(c, freak, 0) > SHOW_TURNS {
        return None;
    }
    crate::trace!(g, p, "{}: a Freak for its Freak Show", g.cities[c].name);
    Some(Choice::Train(freak, UnitAIType::UNITAI_CITY_COUNTER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    /// A city whose garrison can spare a Freak turns it into a Freak Show, once; a city without a
    /// show and without a Freak asks for one.
    #[test]
    fn a_spare_freak_opens_a_freak_show() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(9, &["CIVILIZATION_BALSERAPHS", "CIVILIZATION_MALAKIM"]);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        let c = g.players[us].cities[0];
        let show = d.t::<BuildingType>("BUILDING_FREAK_SHOW");
        let freak = d.t::<UnitType>("UNIT_FREAK");
        g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_FESTIVALS"), true, Some(us), false, false);
        g.city_set_population(c, 8);
        if g.city_production_turns_left_unit(c, freak, 0) <= SHOW_TURNS {
            assert_eq!(show_freak(&g, c, 0), Some(Choice::Train(freak, UnitAIType::UNITAI_CITY_COUNTER)));
        }
        assert_eq!(show_freak(&g, c, 1), None, "not under threat");
        for _ in 0..4 {
            g.player_init_unit(us, freak, 4, 5, Some(UnitAIType::UNITAI_CITY_COUNTER), None);
        }
        assert_eq!(show_freak(&g, c, 0), None, "one stands ready");
        let freaks = |g: &Game| g.players[us].units.iter().filter(|&&u| g.units[u].unit_type == freak && !g.units[u].death_delay).count();
        let v = View::new(&g, us);
        freak_show(&mut g, &v);
        assert_eq!((g.city_num_building(c, show), freaks(&g)), (1, 3));
        let v = View::new(&g, us);
        freak_show(&mut g, &v);
        assert_eq!((g.city_num_building(c, show), freaks(&g)), (1, 3), "one show a city");
        assert_eq!(show_freak(&g, c, 0), None);
    }

    /// Loki seeks a rival's city of little culture at peace, but none where no city changes hands
    /// by culture.
    #[test]
    fn loki_seeks_no_city_that_cannot_flip() {
        let mut g = one_landmass_game_with(9, &["CIVILIZATION_BALSERAPHS", "CIVILIZATION_BANNOR"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        // (Their second city: the first has the palace's culture.)
        g.player_found(them, 15, 5);
        let c = g.player_init_city(them, 11, 5, true, true);
        g.city_set_culture(c, them, 5, false, false);
        assert_eq!(g.city_commerce_rate(c, CommerceType::COMMERCE_CULTURE), 0, "the fixture: no culture made");
        let team = g.players[us].team;
        assert!(disrupt_target(&g, team, c));
        g.setup.options[GameOptionType::GAMEOPTION_NO_CITY_FLIPPING] = true;
        assert!(!disrupt_target(&g, team, c), "Disrupt never takes it");
    }

    /// At peace, with no city to Disrupt, Loki plays in a rival's city for its owner's gold, and goes on
    /// playing there; he stays home while a war is prepared.
    #[test]
    fn loki_entertains_a_rival_s_city() {
        let mut g = one_landmass_game_with(9, &["CIVILIZATION_BALSERAPHS", "CIVILIZATION_BANNOR"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        g.player_found(them, 15, 5);
        let c = g.players[them].cities[0];
        g.city_set_population(c, 6);
        g.city_set_culture(c, them, 500, false, false);
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        g.team_meet(ours, theirs, false);
        let loki_type = g.d.t::<UnitType>("UNIT_LOKI");
        let u = g.player_init_unit(us, loki_type, 14, 5, Some(UnitAIType::UNITAI_HERO), None);
        let grp = g.units[u].group.unwrap();
        g.players[them].gold = 100;
        let gold = g.players[us].gold;
        for turn in 1..=2 {
            g.units[u].moves = 0;
            g.units[u].has_casted = false;
            let mut v = View::new(&g, us);
            v.danger = vec![0; g.map.num_plots()];
            assert!(loki(&mut g, &mut v, grp, u), "turn {turn}");
            assert_eq!(g.unit_plot(u), g.city_plot(c), "turn {turn}");
            assert_eq!((g.players[us].gold - gold, g.players[them].gold), (4 * turn, 100 - 4 * turn), "turn {turn}");
        }
        g.teams[ours].ai_war_plan[theirs] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        g.units[u].has_casted = false;
        let mut v = View::new(&g, us);
        v.danger = vec![0; g.map.num_plots()];
        assert!(!loki(&mut g, &mut v, grp, u), "a war is prepared");
    }

    /// An Arena city with an unhappy citizen sends its spare Warrior into the arena (the city
    /// gets its games: the happiness timer); a content city does not.
    #[test]
    fn an_unhappy_arena_city_holds_games() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(9, &["CIVILIZATION_BALSERAPHS", "CIVILIZATION_MALAKIM"]);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        let c = g.players[us].cities[0];
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_ARENA"), 1);
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        for _ in 0..4 {
            g.player_init_unit(us, warrior, 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        let v = View::new(&g, us);
        arena(&mut g, &v);
        assert_eq!(g.cities[c].happiness_timer, 0, "a content city holds no games");
        g.city_set_population(c, 14);
        assert!(g.city_happy_level(c) < g.city_unhappy_level(c, 0), "the city is unhappy");
        let v = View::new(&g, us);
        arena(&mut g, &v);
        assert!(g.cities[c].happiness_timer > 0, "the arena's games");
    }

    /// Loki, of the lowest tier too, is no fodder for the games: a Warrior goes, or nobody.
    #[test]
    fn loki_does_not_fight_in_the_arena() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(9, &["CIVILIZATION_BALSERAPHS", "CIVILIZATION_MALAKIM"]);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        let c = g.players[us].cities[0];
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_ARENA"), 1);
        g.city_set_population(c, 14);
        for _ in 0..4 {
            g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHER"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        let loki = g.player_init_unit(us, d.t::<UnitType>("UNIT_LOKI"), 4, 5, None, None);
        let spell = d.t::<SpellType>("SPELL_ARENA_BATTLE");
        assert!(g.unit_can_cast(loki, spell, false), "the rules let him");
        let v = View::new(&g, us);
        arena(&mut g, &v);
        assert_eq!(g.cities[c].happiness_timer, 0);
        g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        arena(&mut g, &v);
        assert!(g.cities[c].happiness_timer > 0 && g.units.contains(loki) && !g.units[loki].has_casted);
    }
}
