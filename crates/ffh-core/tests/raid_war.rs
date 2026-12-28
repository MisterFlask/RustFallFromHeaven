//! The raid war (docs/RAIDS.md, section 13): declaring, the cascade's kind, the refusals (no city
//! attacked, bombarded, struck, besieged or entered; no pillage), no war weariness, the cap at a
//! turn's end and what counts in it, the quiet end and its truce, escalation by a declaration,
//! peace, saves; on situations built by hand on a flat map.

use ffh_core::army::Station;
use ffh_core::ffh::spell_unmet::{Sought, SpellUnmet};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::raid_war::{RaidSide, WarKind, RAID_NO_CITY, RAID_NO_PILLAGE};
use ffh_core::setup::GameSetup;
use ffh_core::team::diplomacy::WarRefusal;
use ffh_core::unit::{MissionRefusal, SpellRefusal};
use ffh_data::*;

/// Three players (no barbarians) on one flat block of grassland (x 1..=38, y 2..=9) in an ocean,
/// revealed to all, all met and at peace, the starting units gone. Player 1 has a city on
/// (10, 5) owning every plot with x <= 17 (the plots within 2 of it its countryside); player 0
/// a city on (35, 5) owning x >= 30; player 2 a city on (24, 5) owning x 20..=27. The ocean row
/// y = 1 above player 1's land is player 1's too. No plot has a route.
struct World {
    g: Game,
    p: [PlayerId; 3],
    t: [TeamId; 3],
    city: CityId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    // (The Raiders trait's bigger raids have their own test.)
    let raiders = d.t::<ffh_data::TraitType>("TRAIT_RAIDERS");
    for p in g.player_ids() {
        if g.players[p].traits[raiders] {
            g.player_set_has_trait(p, raiders, false);
        }
    }
    g.log.enabled = true;
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 12, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=9).contains(&y) && (1..=38).contains(&x);
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    let p = [PlayerId(0), PlayerId(1), PlayerId(2)];
    let t = p.map(|p| g.players[p].team);
    for a in 0..3 {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t[a], d.t::<TechType>(tech), true, None, false, false);
        }
        for b in a + 1..3 {
            g.team_meet(t[a], t[b], false);
        }
    }
    g.players[p[0]].turn_active = true;
    g.player_init_city(p[0], 35, 5, true, true);
    g.player_init_city(p[2], 24, 5, true, true);
    let city = g.player_init_city(p[1], 10, 5, true, true);
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        g.plot_set_route_type(q, None, false);
        if g.map.plots[q].plot_city.is_some() {
            continue;
        }
        let owner = if x <= 17 && (1..=9).contains(&y) {
            Some(p[1])
        } else if x >= 30 && (2..=9).contains(&y) {
            Some(p[0])
        } else if (20..=27).contains(&x) && (2..=9).contains(&y) {
            Some(p[2])
        } else {
            None
        };
        g.plot_set_owner(q, owner, false, false);
    }
    for q in g.map.plot_ids() {
        g.plot_update_working_city(q);
    }
    World { g, p, t, city }
}

impl World {
    fn at(&self, x: i32, y: i32) -> PlotIdx {
        self.g.map.plot_xy(x, y).expect("on the map")
    }

    fn unit(&mut self, owner: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.g.d.t::<UnitType>(name);
        self.g.player_init_unit(owner, ty, x, y, None, None)
    }

    /// An army of `n` of `owner`'s units of `name` on (x, y).
    fn army(&mut self, owner: PlayerId, name: &str, n: usize, x: i32, y: i32) -> ArmyId {
        let us: Vec<UnitId> = (0..n).map(|_| self.unit(owner, name, x, y)).collect();
        let a = self.g.army_form(owner, &us).expect("an army");
        self.g.player_army_sync(owner);
        a
    }

    /// Player 0's team declares a raid war on player 1's.
    fn raid(&mut self) {
        let (t0, t1) = (self.t[0], self.t[1]);
        assert!(self.g.team_can_declare_raid(t0, t1));
        self.g.team_declare_raid(t0, t1, false);
    }

    fn kind(&self, a: usize, b: usize) -> WarKind {
        self.g.team_war_kind(self.t[a], self.t[b])
    }

    fn logged(&self, text: &str) -> bool {
        self.g.log.entries.iter().any(|m| m.text.contains(text))
    }

    fn abroad(&self) -> i32 {
        self.g.team_raid_squads_abroad(self.t[0], self.t[1])
    }
}

#[test]
fn the_defines_are_the_designs() {
    let w = world();
    let d = &w.g.d.defines;
    assert_eq!((d.raid_war_squads, d.raid_war_quiet_turns, d.raid_war_truce_turns), (2, 8, 10));
}

#[test]
fn declaring_sets_both_flags_and_the_war() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    assert_eq!(w.kind(0, 1), WarKind::Peace);
    w.raid();
    assert!(w.g.teams[t0].at_war[t1] && w.g.teams[t1].at_war[t0]);
    assert_eq!(w.g.team_raid_side(t0, t1), RaidSide::Raider);
    assert_eq!(w.g.team_raid_side(t1, t0), RaidSide::Raided);
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    assert_eq!(w.kind(1, 0), WarKind::Raid);
    assert!(!w.g.team_at_full_war(t0, t1));
    assert_eq!(w.g.team_raid_quiet_turns_left(t0, t1), Some(8));
    // No second raid, in either direction; a war can be declared on it (it escalates).
    assert_eq!(w.g.team_declare_raid_refusal(t0, t1), Some(WarRefusal::AtWar));
    assert_eq!(w.g.team_declare_raid_refusal(t1, t0), Some(WarRefusal::AtWar));
    assert!(w.g.team_can_declare_war(t0, t1) && w.g.team_can_declare_war(t1, t0));
    // A raid on teams at war is refused too.
    w.g.team_declare_war(w.t[0], w.t[2], false, None);
    assert_eq!(w.g.team_declare_raid_refusal(w.t[0], w.t[2]), Some(WarRefusal::AtWar));
    assert_eq!(w.g.team_declare_war_refusal(w.t[0], w.t[2]), Some(WarRefusal::AtWar));
    // The other side remembers the declaration as any.
    assert_eq!(w.g.players[w.p[1]].ai_memory_count[w.p[0]][MemoryType::MEMORY_DECLARED_WAR], 1);
}

#[test]
fn the_cascade_keeps_the_kind() {
    // The target's vassal.
    let mut w = world();
    w.g.team_set_vassal(w.t[2], w.t[1], true, false);
    w.raid();
    assert_eq!(w.kind(0, 2), WarKind::Raid, "the target's vassal enters as a raid war");
    assert_eq!(w.g.team_raid_side(w.t[0], w.t[2]), RaidSide::Raider);
    // Escalating the master's escalates the vassal's.
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert_eq!((w.kind(0, 1), w.kind(0, 2)), (WarKind::War, WarKind::War));
    // Peace with the master ends the vassal's.
    w.g.team_make_peace(w.t[0], w.t[1], false);
    assert_eq!((w.kind(0, 1), w.kind(0, 2)), (WarKind::Peace, WarKind::Peace));

    // The declarer's vassal.
    let mut w = world();
    w.g.team_set_vassal(w.t[2], w.t[0], true, false);
    w.raid();
    assert_eq!(w.kind(2, 1), WarKind::Raid, "the declarer's vassal enters as a raid war");
    // A raid war's peace ends the vassal's, and clears it.
    w.g.team_make_peace(w.t[0], w.t[1], false);
    assert_eq!(w.kind(2, 1), WarKind::Peace);
    assert_eq!(w.g.team_raid_side(w.t[2], w.t[1]), RaidSide::None);

    // A team that becomes a vassal joins its master's raid war as a raid war.
    let mut w = world();
    w.raid();
    w.g.team_set_vassal(w.t[2], w.t[1], true, false);
    assert_eq!(w.kind(2, 0), WarKind::Raid);
}

#[test]
fn a_new_vassal_at_war_makes_its_masters_raid_a_war() {
    let mut w = world();
    w.raid();
    // Team 2 is at war with team 0; it becomes team 1's vassal: the kinds must agree.
    w.g.team_declare_war(w.t[2], w.t[0], false, None);
    w.g.team_set_vassal(w.t[2], w.t[1], true, false);
    assert_eq!((w.kind(1, 0), w.kind(2, 0)), (WarKind::War, WarKind::War));
}

/// Taunt makes its targets attack the caster's plot: raiders beside the caster's city, whose attack
/// on it does nothing, are none. In the fields, and in a full war, they are.
#[test]
fn taunt_finds_no_target_among_raiders_beside_the_city() {
    let mut w = world();
    let taunt = w.g.d.t::<SpellType>("SPELL_TAUNT");
    w.raid();
    let in_city = w.unit(w.p[1], "UNIT_HARLEQUIN", 10, 5);
    w.unit(w.p[0], "UNIT_AXEMAN", 11, 5);
    assert_eq!(w.g.unit_cast_refusal(in_city, taunt, false), Some(SpellRefusal::Requirement(SpellUnmet::Missing(Sought::TauntTarget(1)))));
    let afield = w.unit(w.p[1], "UNIT_HARLEQUIN", 12, 5);
    assert_eq!(w.g.unit_cast_refusal(afield, taunt, false), None);
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert_eq!(w.g.unit_cast_refusal(in_city, taunt, false), None);
}

#[test]
fn no_city_is_attacked_entered_or_bombarded() {
    let mut w = world();
    let city_plot = w.at(10, 5);
    let guard = w.unit(w.p[1], "UNIT_WARRIOR", 10, 5);
    w.raid();
    let axe = w.unit(w.p[0], "UNIT_AXEMAN", 11, 5);
    // The attack and the engagement.
    assert!(!w.g.unit_can_move_into(axe, city_plot, true, false, false));
    assert!(!w.g.unit_can_move_into(axe, city_plot, true, true, false));
    assert!(!w.g.unit_can_move_or_attack_into(axe, city_plot, false));
    assert_eq!(w.g.unit_raid_war_attack_refusal(axe, city_plot), Some(RAID_NO_CITY));
    assert_eq!(w.g.unit_raid_war_attack_refusal(axe, w.at(12, 5)), None, "the fields are open");
    // A forced attack does nothing.
    w.g.unit_attack(axe, city_plot);
    assert!(w.g.units.contains(guard) && w.g.units[guard].damage == 0);
    assert_eq!(w.g.unit_plot(axe), w.at(11, 5));
    // No ranged or air strike finds a target in it.
    assert_eq!(w.g.unit_air_strike_target(axe, city_plot), None);
    // The bombard.
    let cat = w.unit(w.p[0], "UNIT_CATAPULT", 11, 4);
    assert!(!w.g.city_is_bombardable(w.city, Some(cat)));
    assert_eq!(w.g.unit_bombard_refusal(cat, w.at(11, 4)), Some(MissionRefusal::RaidWarCity));
    // In a war all of it is allowed.
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert!(w.g.unit_can_move_into(axe, city_plot, true, false, false));
    assert_eq!(w.g.unit_raid_war_attack_refusal(axe, city_plot), None);
    assert!(w.g.city_is_bombardable(w.city, Some(cat)));
    assert!(w.g.unit_air_strike_target(axe, city_plot).is_some());
}

#[test]
fn an_empty_city_is_not_walked_into_and_changes_no_hands() {
    let mut w = world();
    let city_plot = w.at(10, 5);
    w.raid();
    let axe = w.unit(w.p[0], "UNIT_AXEMAN", 11, 5);
    assert!(!w.g.unit_can_move_into(axe, city_plot, false, false, false));
    assert!(!w.g.unit_can_move_into(axe, city_plot, true, false, false));
    // Set on its plot by force (a spell, a forced move), the unit takes nothing.
    w.g.unit_set_xy(axe, 10, 5, false);
    assert!(w.g.cities.contains(w.city));
    assert_eq!(w.g.cities[w.city].owner, w.p[1]);
}

#[test]
fn nobody_besieges() {
    let mut w = world();
    w.raid();
    for (x, y) in [(11, 5), (9, 5), (10, 4), (10, 6)] {
        w.unit(w.p[0], "UNIT_WARRIOR", x, y);
    }
    assert!(w.g.city_besiegers(w.city).is_empty());
    assert!(!w.g.city_is_besieged(w.city));
    assert!(!w.g.city_is_invested(w.city));
    let u = w.unit(w.p[0], "UNIT_WARRIOR", 12, 5);
    assert!(!w.g.city_invested_after_move(w.city, &[u], w.at(11, 6)));
    // A war besieges.
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert_eq!(w.g.city_besiegers(w.city).len(), 4);
    assert!(w.g.city_is_besieged(w.city));
}

#[test]
fn a_raid_pillages_nothing() {
    let mut w = world();
    let d = w.g.d;
    let fort = d.t::<ImprovementType>("IMPROVEMENT_FORT");
    let road = d.t::<RouteType>("ROUTE_ROAD");
    let (a, b) = (w.at(15, 5), w.at(14, 6));
    w.g.plot_set_improvement_type(a, Some(fort));
    w.g.plot_set_route_type(b, Some(road), false);
    w.raid();
    let u = w.unit(w.p[0], "UNIT_AXEMAN", 15, 5);
    let v = w.unit(w.p[0], "UNIT_AXEMAN", 14, 6);
    assert!(!w.g.unit_can_pillage(u, a) && !w.g.unit_can_pillage(v, b));
    assert_eq!(w.g.unit_pillage_refusal(u, a), Some(RAID_NO_PILLAGE));
    assert_eq!(w.g.unit_pillage_reason(v, b), Some(MissionRefusal::RaidWarPillage));
    assert!(!w.g.unit_pillage(u));
    assert_eq!(w.g.map.plots[a].improvement_type, Some(fort));
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert!(w.g.unit_can_pillage(u, a));
    assert_eq!(w.g.unit_pillage_refusal(u, a), None);
}

#[test]
fn a_pillage_the_raid_alone_refuses_asks_for_the_war() {
    let mut w = world();
    let d = w.g.d;
    let (fort, farm) = (d.t::<ImprovementType>("IMPROVEMENT_FORT"), d.t::<ImprovementType>("IMPROVEMENT_FARM"));
    let road = d.t::<RouteType>("ROUTE_ROAD");
    let (a, b, field, own, third) = (w.at(15, 5), w.at(14, 6), w.at(12, 5), w.at(32, 5), w.at(22, 5));
    for q in [a, own, third] {
        w.g.plot_set_improvement_type(q, Some(fort));
    }
    w.g.plot_set_route_type(b, Some(road), false);
    w.g.plot_set_improvement_type(field, Some(farm));
    assert!(w.g.plot_is_fields(field));
    w.raid();
    let u = w.unit(w.p[0], "UNIT_AXEMAN", 15, 5);
    let v = w.unit(w.p[0], "UNIT_AXEMAN", 14, 6);
    let f = w.unit(w.p[0], "UNIT_AXEMAN", 12, 5);
    let o = w.unit(w.p[0], "UNIT_AXEMAN", 32, 5);
    let x = w.unit(w.p[0], "UNIT_AXEMAN", 22, 5);
    // The other side's improvement and road: the raid war alone refuses; the rules still refuse.
    assert_eq!(w.g.unit_pillage_asks_war(u, a), Some(w.t[1]));
    assert_eq!(w.g.unit_pillage_asks_war(v, b), Some(w.t[1]));
    assert!(!w.g.unit_can_pillage(u, a) && !w.g.unit_can_pillage(v, b));
    assert_eq!(w.g.unit_pillage_refusal(u, a), Some(RAID_NO_PILLAGE));
    assert_eq!(w.g.unit_pillage_reason(u, a), Some(MissionRefusal::RaidWarPillage));
    // No moves left: no question (the pillage would do nothing).
    let full = w.g.unit_max_moves(u);
    w.g.units[u].moves = full;
    assert_eq!(w.g.unit_pillage_asks_war(u, a), None);
    w.g.units[u].moves = 0;
    // Fields without a road: the fields' reason, as in a war; no question.
    assert_eq!(w.g.unit_pillage_asks_war(f, field), None);
    assert_eq!(w.g.unit_pillage_refusal(f, field), Some("Fields are raided, not pillaged."));
    assert_eq!(w.g.unit_pillage_reason(f, field), Some(MissionRefusal::Fields));
    // Our own land, and a land at peace: no question.
    assert_eq!(w.g.unit_pillage_asks_war(o, own), None);
    assert_eq!(w.g.unit_pillage_asks_war(x, third), None);
    assert!(!w.g.unit_can_pillage(x, third));
    // At war: no question, the pillage goes.
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert_eq!(w.g.unit_pillage_asks_war(u, a), None);
    assert_eq!(w.g.unit_pillage_refusal(f, field), Some("Fields are raided, not pillaged."));
    assert!(w.g.unit_can_pillage(u, a));
    assert!(w.g.unit_pillage(u));
    assert_ne!(w.g.map.plots[a].improvement_type, Some(fort));
}

#[test]
fn a_bombard_the_raid_alone_refuses_asks_for_the_war_at_its_city() {
    let mut w = world();
    w.unit(w.p[1], "UNIT_WARRIOR", 10, 5);
    w.raid();
    let cat = w.unit(w.p[0], "UNIT_CATAPULT", 11, 4);
    let at = w.at(11, 4);
    assert_eq!(w.g.unit_bombard_refusal(cat, at), Some(MissionRefusal::RaidWarCity));
    assert!(!w.g.unit_can_bombard(cat, at));
    assert_eq!(w.g.unit_bombard_target(cat, at), None);
    assert_eq!(w.g.unit_bombard_asks_war(cat, at), Some(w.city));
    // No moves left: no question.
    let full = w.g.unit_max_moves(cat);
    w.g.units[cat].moves = full;
    assert_eq!(w.g.unit_bombard_asks_war(cat, at), None);
    w.g.units[cat].moves = 0;
    // Out of reach: the ordinary refusal, no question.
    let far = w.unit(w.p[0], "UNIT_CATAPULT", 15, 5);
    assert_eq!(w.g.unit_bombard_asks_war(far, w.at(15, 5)), None);
    // The war: the bombard goes through, at that city.
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert_eq!(w.g.unit_bombard_asks_war(cat, at), None);
    assert!(w.g.unit_can_bombard(cat, at));
    assert_eq!(w.g.unit_bombard_target(cat, at), Some(w.city));
}

#[test]
fn a_field_battle_adds_no_war_weariness() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid();
    let fight = |w: &mut World| {
        let def = w.unit(w.p[1], "UNIT_WARRIOR", 14, 5);
        w.g.units[def].damage = 95;
        let att = w.unit(w.p[0], "UNIT_AXEMAN", 15, 5);
        w.g.unit_attack(att, w.at(14, 5));
        assert!(!w.g.units.contains(def), "the defender fell");
    };
    fight(&mut w);
    assert_eq!((w.g.teams[t0].war_weariness[t1], w.g.teams[t1].war_weariness[t0]), (0, 0));
    w.g.team_change_war_weariness(t1, t0, 300);
    assert_eq!(w.g.teams[t1].war_weariness[t0], 0, "no positive change in a raid war");
    // The escalated war accrues it again.
    w.g.team_declare_war(t0, t1, false, None);
    fight(&mut w);
    assert!(w.g.teams[t1].war_weariness[t0] > 0);
}

#[test]
fn weariness_already_there_decays_as_at_peace() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.g.team_set_war_weariness(t0, t1, 1000);
    w.raid();
    w.g.team_do_war_weariness(t0);
    let peace = (1000 + 100 * w.g.d.defines.ww_decay_rate) * w.g.d.defines.ww_decay_peace_percent / 100;
    assert_eq!(w.g.teams[t0].war_weariness[t1], peace);
}

#[test]
fn a_civilian_is_captured_in_the_field() {
    let mut w = world();
    w.raid();
    let worker = w.unit(w.p[1], "UNIT_WORKER", 14, 5);
    let warrior = w.unit(w.p[0], "UNIT_WARRIOR", 15, 5);
    // Moving onto an enemy civilian is an attack that captures it.
    assert!(w.g.unit_can_move_into(warrior, w.at(14, 5), true, false, false));
    w.g.unit_attack(warrior, w.at(14, 5));
    assert!(!w.g.units.contains(worker) || w.g.units[worker].owner == w.p[0]);
    assert!(w.g.map.plots[w.at(14, 5)].units.iter().all(|&u| w.g.units[u].owner == w.p[0]), "captured");
}

#[test]
fn the_raid_order_is_taken() {
    let mut w = world();
    w.raid();
    let a = w.army(w.p[0], "UNIT_WARRIOR", 1, 12, 5);
    assert_eq!(w.g.army_raid_refusal(a, w.city), None);
    w.g.army_set_station(w.p[0], a, Station::Raid(w.city)).expect("the raid order");
    assert_eq!(w.g.army_raid_city(a), Some(w.city));
}

#[test]
fn two_squads_abroad_stay_a_raid() {
    let mut w = world();
    w.raid();
    w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 5);
    w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 7);
    assert_eq!(w.abroad(), 2);
    assert!(w.g.player_raid_wars_over_cap(w.p[0]).is_empty());
    w.g.player_raid_war_cap(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::Raid);
}

#[test]
fn three_squads_make_it_a_war_declared_by_that_side() {
    let mut w = world();
    w.raid();
    for y in [3, 5, 7] {
        w.army(w.p[0], "UNIT_WARRIOR", 1, 14, y);
    }
    assert_eq!(w.abroad(), 3);
    assert_eq!(w.g.player_raid_wars_over_cap(w.p[0]), vec![(w.t[1], 3)]);
    // The other side's end of turn does not count the raider's squads.
    w.g.player_raid_war_cap(w.p[1]);
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    w.g.player_raid_war_cap(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!(w.g.team_raid_side(w.t[0], w.t[1]), RaidSide::None);
    assert!(w.logged("The raid war is now a war."));
    // Declared by team 0: player 1 remembers a second declaration.
    assert_eq!(w.g.players[w.p[1]].ai_memory_count[w.p[0]][MemoryType::MEMORY_DECLARED_WAR], 2);
}

#[test]
fn the_cap_holds_at_the_end_of_a_turn() {
    let mut w = world();
    w.raid();
    for y in [3, 5, 7] {
        w.army(w.p[0], "UNIT_WARRIOR", 1, 14, y);
    }
    w.g.player_do_turn(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::War);
}

#[test]
fn the_raided_side_is_capped_too() {
    let mut w = world();
    w.raid();
    for y in [3, 5, 7] {
        w.army(w.p[1], "UNIT_WARRIOR", 1, 32, y);
    }
    assert_eq!(w.g.team_raid_squads_abroad(w.t[1], w.t[0]), 3);
    w.g.player_raid_war_cap(w.p[1]);
    assert_eq!(w.kind(0, 1), WarKind::War);
}

#[test]
fn units_count_five_to_a_squad_on_each_plot_whatever_their_armies() {
    let mut w = world();
    w.raid();
    // An army and a scout beside it (in an army of its own or none): 2 units, 1 squad.
    w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 5);
    w.unit(w.p[0], "UNIT_SCOUT", 14, 5);
    assert_eq!(w.abroad(), 1);
    // A full army and a scout: 6 units, 2 squads.
    w.army(w.p[0], "UNIT_WARRIOR", 5, 14, 7);
    w.unit(w.p[0], "UNIT_SCOUT", 14, 7);
    assert_eq!(w.abroad(), 3);
    // A scout alone on its plot is a squad.
    w.unit(w.p[0], "UNIT_SCOUT", 12, 3);
    assert_eq!(w.abroad(), 4);
}

#[test]
fn two_small_armies_on_one_plot_are_one_squad() {
    let mut w = world();
    w.raid();
    w.army(w.p[0], "UNIT_WARRIOR", 2, 14, 5);
    w.army(w.p[0], "UNIT_WARRIOR", 2, 14, 5);
    assert_eq!(w.abroad(), 1);
}

#[test]
fn a_stack_split_into_one_unit_armies_counts_as_before() {
    let mut w = world();
    w.raid();
    // Six one-unit armies on one plot (a stack a sally or a blocked step split): still 2 squads.
    for _ in 0..6 {
        w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 5);
    }
    assert_eq!(w.abroad(), 2);
    // A party stretched over two plots counts per plot.
    w.army(w.p[0], "UNIT_WARRIOR", 1, 15, 5);
    assert_eq!(w.abroad(), 3);
}

#[test]
fn a_six_unit_stack_is_two_squads() {
    let mut w = world();
    w.raid();
    w.army(w.p[0], "UNIT_WARRIOR", 6, 14, 5);
    assert_eq!(w.abroad(), 2);
}

#[test]
fn a_summon_abroad_counts() {
    let mut w = world();
    w.raid();
    let s = w.unit(w.p[0], "UNIT_SKELETON", 14, 5);
    w.g.units[s].duration = 3;
    assert_eq!(w.abroad(), 1);
}

#[test]
fn civilians_and_ships_do_not_count() {
    let mut w = world();
    w.raid();
    w.unit(w.p[0], "UNIT_WORKER", 14, 6);
    w.unit(w.p[0], "UNIT_SETTLER", 13, 6);
    w.unit(w.p[0], "UNIT_CARAVAN", 13, 5);
    assert_eq!(w.g.map.plots[w.at(10, 1)].owner, Some(w.p[1]));
    let ship = w.unit(w.p[0], "UNIT_TRIREME", 10, 1);
    let cargo = w.unit(w.p[0], "UNIT_WARRIOR", 10, 1);
    w.g.unit_set_transport_unit(cargo, Some(ship));
    assert_eq!(w.abroad(), 0);
    // Landed, the cargo counts.
    w.g.unit_set_transport_unit(cargo, None);
    w.g.unit_set_xy(cargo, 10, 2, false);
    assert_eq!(w.abroad(), 1);
}

#[test]
fn units_on_the_land_at_the_declaration_count_from_the_next_turn_end() {
    let mut w = world();
    for y in [3, 5, 7] {
        w.army(w.p[0], "UNIT_WARRIOR", 1, 14, y);
    }
    w.raid();
    assert_eq!(w.kind(0, 1), WarKind::Raid, "declaring counts nothing");
    w.g.player_raid_war_cap(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::War);
}

#[test]
fn eight_quiet_turns_give_peace_and_a_truce() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid();
    // A squad abroad keeps it going.
    let a = w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 5);
    for _ in 0..3 {
        w.g.team_raid_war_quiet_step(t0);
    }
    assert_eq!(w.g.team_raid_quiet_turns_left(t0, t1), Some(8));
    // Home: the counter rises once a turn.
    let u = w.g.army_units(a)[0];
    w.g.unit_set_xy(u, 33, 5, false);
    for i in 1..8 {
        w.g.team_raid_war_quiet_step(t0);
        assert_eq!(w.g.team_raid_quiet_turns_left(t0, t1), Some(8 - i));
        assert_eq!(w.g.teams[t1].raid_quiet[t0], i);
    }
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    // The raided side's step does nothing (counted once a turn, at the raider's).
    w.g.team_raid_war_quiet_step(t1);
    assert_eq!(w.g.team_raid_quiet_turns_left(t0, t1), Some(1));
    w.g.team_raid_war_quiet_step(t0);
    assert_eq!(w.kind(0, 1), WarKind::Peace);
    assert_eq!(w.g.team_raid_side(t0, t1), RaidSide::None);
    assert!(w.g.team_has_truce(t0, t1));
    assert_eq!(w.g.teams[t0].truce_until[t1], w.g.game_turn() + 10);
    assert!(w.logged("Truce for 10 turns."));
    for (a, b) in [(t0, t1), (t1, t0)] {
        assert_eq!(w.g.team_declare_war_refusal(a, b), Some(WarRefusal::Truce(b)));
        assert_eq!(w.g.team_declare_raid_refusal(a, b), Some(WarRefusal::Truce(b)));
    }
}

#[test]
fn declaring_war_on_a_raid_war_escalates_it() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.unit(w.p[1], "UNIT_WARRIOR", 10, 5);
    w.raid();
    let axe = w.unit(w.p[0], "UNIT_AXEMAN", 11, 5);
    // The raided side declares: it is the declarer of the war.
    w.g.team_declare_war(t1, t0, false, None);
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!((w.g.team_raid_side(t0, t1), w.g.team_raid_side(t1, t0)), (RaidSide::None, RaidSide::None));
    assert_eq!(w.g.team_raid_quiet_turns_left(t0, t1), None);
    assert_eq!(w.g.players[w.p[0]].ai_memory_count[w.p[1]][MemoryType::MEMORY_DECLARED_WAR], 1);
    // (Team 0 defends a war team 1 declared with a casus belli: half of it, ffh_core::casus_belli.)
    w.g.team_change_war_weariness(t0, t1, 300);
    assert_eq!(w.g.teams[t0].war_weariness[t1], 300 * w.g.d.defines.war_weariness_justified_percent / 100);
    assert!(w.g.unit_can_move_into(axe, w.at(10, 5), true, false, false), "a city can be attacked");
    // The preview of a declaration sees the war it would bring.
    assert!(w.g.team_wars_after_declaring(t0, t1)[t1]);
}

#[test]
fn the_wars_after_declaring_follow_an_escalation() {
    let mut w = world();
    w.g.team_set_vassal(w.t[2], w.t[1], true, false);
    w.raid();
    let wars = w.g.team_wars_after_declaring(w.t[0], w.t[1]);
    assert!(wars[w.t[1]] && wars[w.t[2]]);
}

#[test]
fn peace_clears_the_state() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid();
    w.g.teams[t0].raid_quiet[t1] = 3;
    w.g.teams[t1].raid_quiet[t0] = 3;
    w.g.team_make_peace(t0, t1, false);
    assert!(!w.g.teams[t0].at_war[t1]);
    assert_eq!((w.g.team_raid_side(t0, t1), w.g.team_raid_side(t1, t0)), (RaidSide::None, RaidSide::None));
    assert_eq!((w.g.teams[t0].raid_quiet[t1], w.g.teams[t1].raid_quiet[t0]), (0, 0));
    // A war declared later is a war.
    w.g.team_declare_war(t0, t1, false, None);
    assert_eq!(w.kind(0, 1), WarKind::War);
}

#[test]
fn a_save_keeps_the_raid_war() {
    let mut w = world();
    w.raid();
    w.g.teams[w.t[0]].raid_quiet[w.t[1]] = 4;
    w.g.teams[w.t[1]].raid_quiet[w.t[0]] = 4;
    let h = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    assert_eq!(h.team_raid_side(w.t[0], w.t[1]), RaidSide::Raider);
    assert_eq!(h.team_raid_side(w.t[1], w.t[0]), RaidSide::Raided);
    assert_eq!(h.team_raid_quiet_turns_left(w.t[0], w.t[1]), Some(4));
    assert!(h.save() == w.g.save());
}

#[test]
fn the_messages_name_the_civilizations() {
    let mut w = world();
    let names: Vec<String> = w.p.iter().map(|&p| w.g.player_get_civilization_short_description(p)).collect();
    w.raid();
    assert!(w.logged(&format!("The {} declared a raid war on the {}.", names[0], names[1])), "{:?}", w.g.log.entries.last());
    w.g.team_declare_war(w.t[0], w.t[1], false, None);
    assert!(w.logged(&format!("The {} turned their raid war on the {} into a war.", names[0], names[1])));
    w.g.team_make_peace(w.t[0], w.t[1], false);
    assert!(!w.logged("ended their raid war"), "a war's peace is a war's");
    w.g.team_declare_raid(w.t[0], w.t[1], false);
    w.g.team_make_peace(w.t[0], w.t[1], false);
    assert!(w.logged(&format!("The {} and the {} ended their raid war.", names[0], names[1])));
}

/// A Raiders leader's raid war allows 2 more squads; the other side keeps its own limit.
#[test]
fn a_raiders_leader_may_have_four_squads_abroad() {
    let mut w = world();
    w.raid();
    let raiders = w.g.d.t::<ffh_data::TraitType>("TRAIT_RAIDERS");
    assert_eq!((w.g.team_raid_war_squads(w.t[0]), w.g.team_raid_war_squads(w.t[1])), (2, 2));
    w.g.player_set_has_trait(w.p[0], raiders, true);
    assert_eq!((w.g.team_raid_war_squads(w.t[0]), w.g.team_raid_war_squads(w.t[1])), (4, 2));
    for y in [3, 4, 6, 7] {
        w.army(w.p[0], "UNIT_WARRIOR", 1, 14, y);
    }
    assert_eq!(w.abroad(), 4);
    assert!(w.g.player_raid_wars_over_cap(w.p[0]).is_empty());
    w.g.player_raid_war_cap(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    w.army(w.p[0], "UNIT_WARRIOR", 1, 14, 5);
    w.g.player_raid_war_cap(w.p[0]);
    assert_eq!(w.kind(0, 1), WarKind::War);
}
