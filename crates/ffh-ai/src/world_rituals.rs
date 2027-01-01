//! The AI's world ritual (docs/CARDS.md, "World rituals"): the project whose completion brings the
//! civilization's world spell (an untargeted one takes effect at completion, so the ritual is
//! started when its moment holds: `world_spells::ready_for_ritual`; a targeted one as soon as the
//! rest holds, unless the civilization's own condition, [`civ_gate`], waits for a use). Once a
//! turn, after the empire decisions, a player with no cast pending and
//! no ritual under way starts it in its city with the most production, when it has no settler to
//! found with ([`expanding`]) nor one in training in that city, no city in peril, and the price is right: that city completes it within
//! [`MAX_TURNS`] turns ([`MOMENT_TURNS`] when the spell is for the fighting now), and a repeat, whose
//! cost has doubled, takes at most [`REPEAT_EMPIRE_TURNS`] turns of the whole empire's production. A
//! spell that defends our land from the enemies on it now (`world_spells::defends_now`) waits for neither
//! the settlers nor the end of the peril. The AI never sets a
//! ritual under way aside (any project: every project is a ritual, ffh-core's `ffh::rituals`):
//! nothing it queues goes in front of one ([`locked`]), so only losing the city ends it. It never
//! tries a gold hurry on one (the rules refuse it); its population hurries are for urgent units
//! only (`empire::hurry`), as for any other build. A civilization's own condition ([`civ_gate`]) can hold a ritual back.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::view::View;
use crate::Ai;

/// The most turns of its best city's production a world ritual may take for the AI to start it.
pub const MAX_TURNS: i32 = 20;

/// The most turns for a ritual whose spell is for the fighting now (`world_spells::for_the_moment`):
/// an army at a border or enemies on our land are seldom there much longer. Ad hoc.
pub const MOMENT_TURNS: i32 = 8;

/// The most turns of all our cities' production together that a repeated ritual may cost. Each
/// completion doubles the price for the same effect, and [`MAX_TURNS`] alone let an empire of two
/// cities put most of its first hundred turns into them. Ad hoc.
pub const REPEAT_EMPIRE_TURNS: i32 = 8;

/// With this many cities a world ritual no longer waits for settlers ([`expanding`]). Ad hoc.
const EXPANDED_CITIES: usize = 4;

/// The chance (per mille) that city `c` falls, with the reinforcements that can arrive in time,
/// at which the AI gives up a ritual's progress for a defender. `oracle::city_holds`
/// (`forecast::holds`) plays the rules' battles of the enemy stacks in reach against the garrison;
/// as the ledger's `holds2_reinforced` (docs/CALIBRATION.md) its answers are ordered: under 10%
/// predicted, 5% of the cities fell; from 20% on, 12-18% and more. A lost city costs far more than
/// a ritual's progress, so the bar is well under an even chance.
pub const GIVE_UP_PERMILLE: i32 = 250;

/// Is a ritual (any project, a lifeboat building) the first build of city `c` (the AI puts nothing in
/// front of it: that would lose its production; one ordered this turn, with none yet, would wait
/// behind unit after unit)? Not while an enemy force in reach is a credible
/// threat to take the city ([`GIVE_UP_PERMILLE`]): a unit in sight that the garrison holds does
/// not interrupt the ritual.
pub fn locked(g: &Game, c: CityId) -> bool {
    g.city_head_ritual(c).is_some() && !in_danger(g, c)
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

/// Has `p` few cities and a settler to found with: one alive or in training with a site left, or one
/// that its city `c` would train now or once it has grown (`expansion::settler_choice`)? The ritual
/// would hold the city that builds the settlers.
fn expanding(ai: &Ai, g: &Game, p: PlayerId, c: CityId) -> bool {
    if g.players[p].num_cities() >= EXPANDED_CITIES as i32 {
        return false;
    }
    crate::production::count_ai(g, p, UnitAIType::UNITAI_SETTLE) > 0 && !crate::sites::sites(ai, g, p).is_empty()
        || crate::expansion::settler_choice(ai, g, c, p, 0, 0) != crate::expansion::SettlerPlan::No
}

/// Is a settler the first build of city `c`? The ritual, put in front of it, would hold it back.
fn trains_settler(g: &Game, c: CityId) -> bool {
    g.cities[c].order_queue.first().is_some_and(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == UnitAIType::UNITAI_SETTLE.i())
}

/// Is the price of ritual `pr` in city `c` of `p` right (module doc)?
fn affordable(g: &Game, p: PlayerId, c: CityId, pr: ProjectType, max_turns: i32) -> bool {
    if g.city_production_turns_left_project(c, pr, 0) > max_turns {
        return false;
    }
    let empire: i32 = g.players[p].cities.iter().map(|&o| g.city_current_production_difference(o, false, false).max(0)).sum();
    g.player_world_ritual_net_completions(p) == 0 || g.city_production_needed_project(c, pr) <= REPEAT_EMPIRE_TURNS * empire
}

/// Once a turn: start the world ritual where and when it is worth it (module doc).
pub fn turn(ai: &Ai, g: &mut Game, v: &View) {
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
    let spell = g.world_ritual_spell(pr).filter(|&s| !g.world_spell_targeted(s));
    if spell.is_some_and(|s| !crate::world_spells::ready_for_ritual(g, p, s)) {
        return;
    }
    let defends = spell.is_some_and(|s| crate::world_spells::defends_now(g, p, s));
    if !defends && !v.peril.is_empty() {
        return;
    }
    let Some(c) = g.players[p].cities.iter().copied().max_by_key(|&c| (g.city_current_production_difference(c, false, false), std::cmp::Reverse(c))) else { return };
    let max_turns = if spell.is_some_and(|s| crate::world_spells::for_the_moment(g, s)) { MOMENT_TURNS } else { MAX_TURNS };
    if !g.city_can_create(c, pr, false, false) || !affordable(g, p, c, pr, max_turns) {
        return;
    }
    // (A city about to fall builds a defender, not the ritual that would save the others.)
    if if defends { in_danger(g, c) } else { expanding(ai, g, p, c) || trains_settler(g, c) } {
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
/// Reinforced on each golem) only with a golem that fights (the Mud Golem, a worker, does
/// not count) for each unit of its price: [`UPGRADE_GOLEMS`], then twice as many ([`doubled`]); Frozen Passage (the Illians') only when
/// it has a target worth casting at now (`civs::illians::frozen_passage_has_use`), looked for
/// every [`FROZEN_PASSAGE_EVERY`] turns (staggered by player; on the other turns, no); The Cull
/// (the Doviello's) only with a plot it would be cast on now (`civs::doviello::cull_plot`). And the
/// spells whose own requirement can fail for good, when the completed ritual would bring nothing:
/// Hyborem's Whisper only with the third Ashen Veil city it needs, Rally only under Crusade, For
/// the Horde only with another civilization on a landmass of ours, The Delve only with two hills whose
/// tunnel would shorten the way between two of our cities (`lanun_khazad::delve_worth_digging`), by twice as
/// much at twice the price, Worldbreak only for a city worth a gate
/// (`wild_gates::worth_a_ritual`), Wellspring only with a plot that can take one
/// (`civs::amurites::wellspring_has_plot`).
pub(crate) fn civ_gate(g: &Game, p: PlayerId, pr: ProjectType) -> bool {
    let d = g.d;
    match d.projects[pr].base.type_.as_str() {
        "PROJECT_RITUAL_UPGRADE" => {
            let golem = d.t::<PromotionType>("PROMOTION_GOLEM");
            let golems = g.players[p].units.iter().filter(|&&u| g.units.contains(u) && g.units[u].has_promotion[golem] && d.units[g.units[u].unit_type].attack_rating() > 0).count();
            golems as i32 >= doubled(g, p, pr, UPGRADE_GOLEMS)
        }
        "PROJECT_RITUAL_FROZEN_PASSAGE" => (g.game_turn() + p.0 as i32) % FROZEN_PASSAGE_EVERY == 0 && crate::civs::illians::frozen_passage_has_use(g, p),
        "PROJECT_RITUAL_HYBOREMS_WHISPER" => g.cf_get_ashen_veil_city(3).is_some(),
        "PROJECT_RITUAL_RALLY" => g.player_is_civic(p, d.t::<CivicType>("CIVIC_CRUSADE")),
        "PROJECT_RITUAL_FOR_THE_HORDE" => g.horde_can_muster(p),
        "PROJECT_RITUAL_THE_DELVE" => crate::lanun_khazad::delve_worth_digging(g, p, doubled(g, p, pr, crate::lanun_khazad::DELVE_SHORTCUT)),
        "PROJECT_RITUAL_THE_CULL" => crate::civs::doviello::cull_plot(g, p).is_some(),
        "PROJECT_RITUAL_WORLDBREAK" => crate::wild_gates::worth_a_ritual(g, p),
        "PROJECT_RITUAL_WELLSPRING" => crate::civs::amurites::wellspring_has_plot(g, p),
        _ => true,
    }
}

/// The golems that make the Upgrade worth its first price (a stack of Reinforced on each). Ad hoc.
const UPGRADE_GOLEMS: i32 = 4;

/// The use `first` that makes ritual `pr` worth its first price, grown as its price has grown by `p`'s
/// completions: at twice the price, twice the use.
fn doubled(g: &Game, p: PlayerId, pr: ProjectType, first: i32) -> i32 {
    ffh_core::ffh::world_rituals::grow_cost(first, g.d.projects[pr].repeat_cost_percent, g.player_world_ritual_net_completions(p))
}

/// How often (turns) the AI looks for a use of Frozen Passage before starting its ritual
/// ([`civ_gate`]): the search scores every water plot in range of our borders. Ad hoc.
pub const FROZEN_PASSAGE_EVERY: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    /// A ritual whose spell could not take effect is not started: Hyborem's Whisper before a third
    /// Ashen Veil city that is no capital, Rally without Crusade, For the Horde with
    /// no other civilization on our landmass.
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

        assert!(!gate(&g, "PROJECT_RITUAL_FOR_THE_HORDE"), "no city of ours");
        g.player_init_city(us, 3, 8, true, true);
        assert!(gate(&g, "PROJECT_RITUAL_FOR_THE_HORDE"));
    }

    /// Upgrade serves golems in battle: the Mud Golem, a worker, opens no ritual.
    #[test]
    fn mud_golems_do_not_start_the_upgrade() {
        let mut g = crate::testkit::one_landmass_game_with(32, &["CIVILIZATION_LUCHUIRP", "CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        let upgrade = d.t::<ProjectType>("PROJECT_RITUAL_UPGRADE");
        let golem = d.t::<PromotionType>("PROMOTION_GOLEM");
        for (name, opens) in [("UNIT_MUD_GOLEM", false), ("UNIT_WOOD_GOLEM", true)] {
            for _ in 0..4 {
                let u = g.player_init_unit(us, d.t::<UnitType>(name), 4, 5, None, None);
                assert!(g.units[u].has_promotion[golem], "{name}");
            }
            assert_eq!(civ_gate(&g, us, upgrade), opens, "4 {name}");
        }
        // The second costs twice as much: for twice the golems.
        g.players[us].world_ritual_completions = 1;
        assert!(!civ_gate(&g, us, upgrade));
        for _ in 0..4 {
            g.player_init_unit(us, d.t::<UnitType>("UNIT_WOOD_GOLEM"), 4, 5, None, None);
        }
        assert!(civ_gate(&g, us, upgrade));
    }

    /// The Delve is dug for a way between two of our cities that a tunnel shortens: not for two hills
    /// beside one city, nor for a way that a tunnel shortens already.
    #[test]
    fn the_delve_waits_for_a_way_to_shorten() {
        let mut g = crate::testkit::one_landmass_game_with(33, &["CIVILIZATION_KHAZAD", "CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        let delve = g.d.t::<ProjectType>("PROJECT_RITUAL_THE_DELVE");
        g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(us, 13, 5, true, true);
        let hill = |g: &mut Game, x: i32, y: i32| {
            let t = g.map.plot_xy(x, y).unwrap();
            g.plot_set_plot_type(t, PlotType::PLOT_HILLS, false);
            g.plot_set_owner(t, Some(us), false, false);
            t
        };
        assert!(!civ_gate(&g, us, delve), "flat land");
        let west = hill(&mut g, 4, 6);
        hill(&mut g, 5, 6);
        assert!(!civ_gate(&g, us, delve), "both beside one city");
        let east = hill(&mut g, 13, 6);
        assert!(civ_gate(&g, us, delve));
        hill(&mut g, 12, 6);
        g.delves.push((west, east));
        assert!(!civ_gate(&g, us, delve), "the way has a tunnel");
        g.delves.clear();
        g.players[us].world_ritual_completions = 2;
        assert!(!civ_gate(&g, us, delve), "four times the price");
    }

    /// A small empire with a site to found on trains its settler, not the ritual; with nowhere to
    /// found, one city is enough; and a repeat at twice the price waits for the production.
    #[test]
    fn the_ritual_waits_for_the_settlers() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_LUCHUIRP", "CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        let upgrade = d.t::<ProjectType>("PROJECT_RITUAL_UPGRADE");
        crate::testkit::plains_are_sites(&mut g, us);
        let c = g.player_init_city(us, 4, 5, true, true);
        g.city_set_population(c, 5);
        if let Some(t) = d.projects[upgrade].tech_prereq {
            let team = g.players[us].team;
            g.team_set_has_tech(team, t, true, Some(us), false, false);
        }
        for _ in 0..8 {
            g.player_init_unit(us, d.t::<UnitType>("UNIT_WOOD_GOLEM"), 4, 5, None, None);
        }
        let started = |g: &mut Game| {
            g.city_clear_order_queue(c);
            let left = g.city_production_needed_project(c, upgrade) - 1;
            g.cities[c].project_production[upgrade] = left;
            let v = View::new(g, us);
            turn(&Ai::new(), g, &v);
            g.player_world_ritual_city(us, upgrade).is_some()
        };
        assert!(!started(&mut g), "land to found on");
        crate::testkit::cities_only_where(&mut g, |_, _| false);
        assert!(started(&mut g), "one city, and no more to come");
        // A settler half trained is finished first, however many cities we have.
        g.city_clear_order_queue(c);
        assert!(!trains_settler(&g, c));
        g.city_push_order(c, OrderType::ORDER_TRAIN, d.t::<UnitType>("UNIT_SETTLER").i(), UnitAIType::UNITAI_SETTLE.i(), false, false, false, true);
        assert!(trains_settler(&g, c));
        g.players[us].world_ritual_completions = 1;
        assert!(!started(&mut g), "twice the price for one city");
    }

    /// A ritual under way is kept while the garrison holds the enemy beside the city, and given up
    /// when nobody is left in the city to hold it.
    #[test]
    fn an_empty_city_beside_an_enemy_gives_its_ritual_up() {
        let (mut g, c, ours, _) = crate::military_alloc::tests::game_at(6);
        let d = g.d;
        let us = PlayerId(0);
        for u in ours {
            g.unit_kill(u, false, None);
        }
        let pr = d.projects.keys().find(|&pr| g.project_is_ritual(pr)).expect("a ritual");
        g.city_clear_order_queue(c);
        g.cities[c].order_queue.push(ffh_core::structs::OrderData { order_type: OrderType::ORDER_CREATE, data1: pr.i(), data2: -1, save: false, empire: false, muster: None });
        g.cities[c].project_production[pr] = 5;
        assert!(g.city_ritual_in_progress(c).is_some());
        let guards: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None)).collect();
        assert!(!in_danger(&g, c) && locked(&g, c), "four champions hold three warriors");
        let cp = g.city_plot(c);
        for u in g.map.plots[cp].units.clone() {
            g.unit_kill(u, false, None);
        }
        assert!(guards.iter().all(|&u| !g.units.contains(u)));
        assert!(in_danger(&g, c) && !locked(&g, c), "nobody holds it");
    }

    /// A ritual ordered this turn, with no production in it yet, is kept by the emergency switch's
    /// clearing of the queue, but gives way to a defender once an enemy force can take the city.
    #[test]
    fn a_ritual_ordered_this_turn_is_kept_while_the_city_holds() {
        let mut g = crate::testkit::one_landmass_game_with(36, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let c = g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 15, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let ritual = d.t::<ProjectType>("PROJECT_RITUAL_SANCTUARY");
        g.city_clear_order_queue(c);
        g.city_push_order(c, OrderType::ORDER_CREATE, ritual.i(), -1, false, false, false, true);
        assert!(g.city_ritual_in_progress(c).is_none() && locked(&g, c));
        crate::production::clear_own_orders(&mut g, c, crate::production_alloc::Writer::Emergency);
        assert!(g.city_head_ritual(c).is_some(), "kept");
        let (a, b) = (g.players[us].team, g.players[them].team);
        g.team_meet(a, b, false);
        g.team_declare_war(a, b, false, None);
        for _ in 0..8 {
            g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        assert!(in_danger(&g, c) && !locked(&g, c));
        crate::production::emergency(&Ai::new(), &mut g, us);
        assert!(g.city_head_ritual(c).is_none(), "a defender first");
    }
}
