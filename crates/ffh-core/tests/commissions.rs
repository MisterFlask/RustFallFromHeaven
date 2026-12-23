//! Commissions (docs/MUSTER.md, sections 5 and 8; `army/commission.rs`): the cap with cities, the
//! command and its refusals, adopting and leaving Military State, losing cities, the turn's
//! check, and automatic promotion. Every situation is built by hand.

mod military;

use ffh_core::army::Station;
use ffh_core::ids::*;
use ffh_data::*;
use military::*;

#[test]
fn the_cap_grows_with_cities() {
    let mut w = world();
    assert_eq!(w.g.player_commission_civic(P0), None);
    assert_eq!(w.g.player_commission_cap(P0), 0);
    assert!(w.g.player_commission_cap_calc(P0).is_empty());
    w.adopt();
    assert_eq!(w.g.player_commission_civic(P0), Some(w.military_state()));
    assert_eq!(w.g.player_commission_cap(P0), 2);
    assert_eq!(w.g.player_commission_cap_calc(P0), ["Armies: 2 + 2 cities / 3 = 2."]);
    w.g.player_init_city(P0, 12, 6, true, true);
    assert_eq!(w.g.player_commission_cap(P0), 3);
    assert_eq!(w.g.player_commission_cap_calc(P0), ["Armies: 2 + 3 cities / 3 = 3."]);
    // The barbarians hold none.
    assert_eq!(w.g.player_commission_cap(w.g.barbarian_player()), 0);
}

#[test]
fn the_command_and_its_refusals() {
    let mut w = world();
    let a = w.army(3, 10, 6);
    assert_eq!(w.g.armies[a].name, "1st Group");
    assert_eq!(w.g.army_commission_refusal(a), Some("Requires Military State.".to_string()));
    assert!(w.g.army_commission(P0, a).is_err());
    w.adopt();
    // (Adopting formed it into an army, the largest squad, promoting its default name.)
    assert!(w.g.armies[a].commissioned);
    assert_eq!(w.g.armies[a].name, "1st Army");
    assert_eq!(w.g.army_commission_refusal(a), Some("Already an army.".to_string()));
    w.g.army_decommission(P0, a).unwrap();
    assert!(!w.g.armies[a].commissioned);
    assert_eq!(w.g.armies[a].name, "1st Group");
    assert!(w.told("1st Army dissolved."));
    assert!(w.g.army_decommission(P0, a).is_err());
    w.g.army_commission(P0, a).unwrap();
    assert!(w.g.armies[a].commissioned);
    assert_eq!(w.g.armies[a].name, "1st Army");
    assert!(w.told("1st Army formed."));
    // A fleet.
    let ship = w.unit("UNIT_TRIREME", 10, 1);
    w.g.player_army_sync(P0);
    let fleet = w.g.units[ship].army.expect("a fleet");
    assert_eq!(w.g.army_commission_refusal(fleet), Some("A fleet cannot form an army.".to_string()));
    // A lone unit may form one (no size refusal); the cap: 2.
    let lone = w.army(1, 14, 6);
    assert_eq!(w.g.army_commission_refusal(lone), None);
    w.g.army_commission(P0, lone).unwrap();
    let third = w.army(2, 16, 6);
    assert_eq!(w.g.army_commission_refusal(third), Some("Armies: 2 of 2 in use.".to_string()));
    // A disbanding squad.
    w.g.army_disband(P0, third).unwrap();
    w.g.army_decommission(P0, lone).unwrap();
    assert_eq!(w.g.army_commission_refusal(third), Some("The group is disbanding.".to_string()));
    ffh_harness::check::check(&w.g);
}

#[test]
fn giving_a_commission_ends_a_muster_paid_by_the_city() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    w.adopt();
    let a = w.army_in(w.home, 2);
    assert!(!w.g.armies[a].commissioned);
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.g.cities[w.home].order_queue.iter().filter(|o| o.muster == Some(a)).count(), 1);
    w.g.army_commission(P0, a).unwrap();
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(!w.g.cities[w.home].order_queue.iter().any(|o| o.muster.is_some()));
    assert!(w.told("(formed into an army). 1 order withdrawn."));
    ffh_harness::check::check(&w.g);
}

#[test]
fn adopting_commissions_the_largest_armies_and_leaving_drops_them() {
    let mut w = world();
    // (The younger army of three has the lower id: the age decides, not the id.)
    let new_three = w.army(3, 14, 6);
    let five = w.army(5, 10, 6);
    let old_three = w.army(3, 12, 6);
    let lone = w.army(1, 16, 6);
    w.g.armies[new_three].formed_turn = w.g.armies[old_three].formed_turn + 1;
    // A third city: a cap of 3; the lone unit is passed over.
    w.g.player_init_city(P0, 20, 6, true, true);
    assert_eq!(w.g.player_commissions_on_adoption(P0), 3);
    w.adopt();
    assert_eq!(w.g.player_commissions_on_adoption(P0), 0);
    assert!(w.g.armies[five].commissioned && w.g.armies[old_three].commissioned && w.g.armies[new_three].commissioned);
    assert!(!w.g.armies[lone].commissioned);
    assert!(w.told("Military State: 3 armies formed."));
    // With a cap of 2, the older of two armies of one size goes first.
    w.leave();
    assert_eq!(w.g.player_commissions(P0), 0);
    assert!(w.told("Military State left: 3 armies dissolved."));
    let third_city = w.g.players[P0].cities[2];
    w.g.player_acquire_city(PlayerId(1), third_city, false, true, true);
    assert_eq!(w.g.player_commissions_on_adoption(P0), 2);
    w.adopt();
    assert!(w.g.armies[five].commissioned && w.g.armies[old_three].commissioned);
    assert!(!w.g.armies[new_three].commissioned && !w.g.armies[lone].commissioned);
    assert!(w.told("Military State: 2 armies formed."));
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_commission_changes_the_squads_at_once() {
    let mut w = world();
    let a = w.army(7, 10, 6);
    w.g.player_army_sync(P0);
    let units = w.g.army_units(a);
    // Seven warriors: two ordinary squads, every unit in one.
    assert!(units.iter().all(|&u| w.g.units[u].squad.is_some_and(|s| !w.g.squad_is_dealt(s))));
    w.adopt();
    assert!(w.g.armies[a].commissioned);
    // One dealt record, held by the five units of the squad dealt now; the reserve holds none.
    let held: Vec<SquadId> = units.iter().filter_map(|&u| w.g.units[u].squad).collect();
    assert_eq!(held.len(), 5);
    assert!(held.iter().all(|&s| s == held[0] && w.g.squad_is_dealt(s)));
    assert_eq!(w.g.squads.iter().filter(|(_, sq)| sq.dealt).count(), 1);
    // Taking it back: ordinary squads again, the record gone.
    w.g.army_decommission(P0, a).unwrap();
    assert!(units.iter().all(|&u| w.g.units[u].squad.is_some_and(|s| !w.g.squad_is_dealt(s))));
    assert_eq!(w.g.squads.iter().filter(|(_, sq)| sq.dealt).count(), 0);
}

#[test]
fn losing_a_city_removes_no_commission() {
    let mut w = world();
    let third_city = w.g.player_init_city(P0, 20, 6, true, true);
    let armies: Vec<ArmyId> = (0..3).map(|i| w.army(2, 10 + 2 * i, 6)).collect();
    w.adopt();
    assert_eq!(w.g.player_commissions(P0), 3);
    w.g.player_acquire_city(PlayerId(1), third_city, false, true, true);
    w.g.player_army_sync(P0);
    assert_eq!(w.g.player_commission_cap(P0), 2);
    assert_eq!(w.g.player_commissions(P0), 3);
    assert!(armies.iter().all(|&a| w.g.armies[a].commissioned));
    let more = w.army(2, 30, 6);
    assert_eq!(w.g.army_commission_refusal(more), Some("Armies: 3 of 2 in use.".to_string()));
    // The turn's check: without the civic, none is held (here set by hand).
    w.g.player_commission_turn(P0);
    assert_eq!(w.g.player_commissions(P0), 3);
    w.leave();
    w.g.armies[armies[0]].commissioned = true;
    w.g.player_commission_turn(P0);
    assert_eq!(w.g.player_commissions(P0), 0);
}

#[test]
fn merged_and_split_armies() {
    let mut w = world();
    let a = w.army(4, 10, 6);
    let b = w.army(2, 10, 6);
    w.adopt();
    assert!(w.g.armies[a].commissioned && w.g.armies[b].commissioned);
    // A split-off part is a new army, not commissioned.
    let part = w.g.army_units(a)[..2].to_vec();
    let split = w.g.army_split(P0, &part).unwrap();
    assert!(!w.g.armies[split].commissioned && w.g.armies[a].commissioned);
    // Merging never ends a commission no other army holds: `b` takes the plain group in.
    w.g.army_merge(P0, b, split).unwrap();
    assert!(!w.g.armies.contains(split));
    assert!(w.g.armies[b].commissioned);
    assert_eq!(w.g.army_units(b).len(), 4);
    assert_eq!(w.g.player_commissions(P0), 2);
    // Of two commissioned armies, the one joined stays and the other's commission is free again.
    w.g.army_merge(P0, b, a).unwrap();
    assert!(!w.g.armies.contains(b) && w.g.armies[a].commissioned);
    assert_eq!(w.g.army_units(a).len(), 6);
    assert_eq!(w.g.player_commissions(P0), 1);
    ffh_harness::check::check(&w.g);
}

#[test]
fn automatic_promotion() {
    let mut w = world();
    let a = w.army(2, 10, 6);
    let units = w.g.army_units(a);
    let (u, v) = (units[0], units[1]);
    // Promotion-ready before the commission: it waits for its owner.
    w.g.units[u].experience = 10;
    w.g.unit_test_promotion_ready(u);
    assert!(w.g.units[u].promotion_ready);
    assert!(!w.g.unit_promotion_is_automatic(u));
    let level = w.g.units[u].level;
    // Commissioned (by the adoption): its pending promotions are picked.
    w.adopt();
    assert!(w.g.armies[a].commissioned && w.g.unit_promotion_is_automatic(u));
    assert!(!w.g.units[u].promotion_ready);
    assert!(level >= 3);
    assert_eq!(w.g.units[u].level, level, "XP already gave the levels");
    assert!(w.g.unit_career(u).primary.is_some());
    assert!(w.g.unit_career(u).secondary.is_some());
    // A promotion that becomes ready does not wake the army; the next sync picks it.
    let grp = w.g.armies[a].group.unwrap();
    w.g.group_set_activity_type(grp, ActivityType::ACTIVITY_SLEEP);
    w.g.units[v].experience = 10;
    w.g.unit_test_promotion_ready(v);
    assert!(w.g.units[v].promotion_ready);
    assert_eq!(w.g.groups[grp].activity_type, ActivityType::ACTIVITY_SLEEP);
    w.g.player_army_sync(P0);
    assert!(!w.g.units[v].promotion_ready && w.g.units[v].level > 1);
    // Not for an arcane caster.
    let adept = w.unit("UNIT_ADEPT", 10, 6);
    w.g.army_join(P0, &[adept], a).unwrap();
    assert_eq!(w.g.units[adept].army, Some(a));
    assert!(!w.g.unit_promotion_is_automatic(adept));
    w.g.units[adept].experience = 10;
    w.g.unit_test_promotion_ready(adept);
    w.g.player_army_sync(P0);
    assert!(w.g.units[adept].promotion_ready);
    // Not for a hero.
    let hero = w.g.d.t::<PromotionType>("PROMOTION_HERO");
    w.g.units[u].has_promotion[hero] = true;
    assert!(!w.g.unit_promotion_is_automatic(u));
}

/// A Wonder's promotion can harm its unit: with no choice from the controller it is left open, not
/// taken because it is the only offer.
#[test]
fn automatic_promotion_takes_no_card_promotion_by_itself() {
    let mut w = world();
    let a = w.army_of("UNIT_AXEMAN", 2, 10, 6);
    let u = w.g.army_units(a)[0];
    w.g.units[u].experience = 30;
    w.g.unit_test_promotion_ready(u);
    let shield = w.g.d.t::<PromotionType>("PROMOTION_SHIELDBEARER");
    let team = w.g.players[P0].team;
    w.g.team_set_has_tech(team, w.g.d.t("TECH_CARD_SHIELDBEARER"), true, Some(P0), false, false);
    w.adopt();
    assert!(w.g.unit_promotion_is_automatic(u));
    let career = w.g.unit_career(u);
    assert!(career.primary.is_some() && career.secondary.is_some());
    assert_eq!(w.g.unit_promotion_options(u), [shield]);
    assert!(!w.g.units[u].has_promotion[shield]);
}

#[test]
fn grouping_preserves_commissioned_army() {
    let mut w = world();
    // An older uncommissioned lone unit on the tile, plus a newer commissioned legion.
    let old = w.army(1, 10, 6);
    let legion = w.army(4, 10, 6);
    w.adopt();
    assert!(!w.g.armies[old].commissioned && w.g.armies[legion].commissioned);
    // Grouping the legion's units into the older unit's selection group (as Civ4 Group does).
    let old_grp = w.g.armies[old].group.unwrap();
    for u in w.g.army_units(legion) {
        w.g.unit_join_group(u, Some(old_grp), true);
    }
    w.g.player_army_sync(P0);
    // The commissioned legion survives and keeps its commission.
    assert!(w.g.armies.contains(legion) && w.g.armies[legion].commissioned);
    assert!(!w.g.armies.contains(old));
    assert_eq!(w.g.army_units(legion).len(), 5);
    ffh_harness::check::check(&w.g);
}
