//! Items lying on the map (Orthus's Axe, the Crown of Command, a Healing Salve: units a unit picks
//! up as a promotion, `SPELL_TAKE_*`) and Treasure Chests.
//!
//! - **Who takes an item** ([`may_take`], asked by `casting::castable_spells`): of our units on its
//!   plot that can, the best fighter by the rules' rating (the measure by which they let one unit
//!   take an item from another). Only a unit that can use and keep it: not a Worker, Settler or
//!   Caravan, nor a summon that expires or is made to be spent, with which the item only lies on
//!   the ground again somewhere else. A scout takes one that no fighter can come for: its road
//!   leads away from the army.
//! - **Fetching** ([`turn`], once a turn before our units move): an item of ours that lies where no
//!   unit of ours may take it is fetched by an idle fighter within [`FETCH_TURNS`] turns, a chest
//!   by the nearest idle unit, the cheapest first (its traps hurt, but cannot kill), which opens it
//!   on arrival (`SPELL_OPEN_CHEST`; docs/AI_ONLY_RULES.md, D). One unit each.

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::reach::Flood;

/// How far away, in turns, an idle unit comes for an item or a chest.
const FETCH_TURNS: i32 = 10;

/// How many idle units, nearest first, are asked for their way to one.
const FETCH_ASKED: usize = 6;

/// A unit hurt more than this heals first: it is sent nowhere, and opens no chest (fire takes 50 hit
/// points, poison 25).
const MAX_DAMAGE: i32 = 20;

/// The item spell `s` picks up, from the ground or from another unit.
fn item_of(d: &GameData, s: SpellType) -> Option<PromotionType> {
    let i = &d.spells[s];
    let lying = i.unit_in_stack_prereq.and_then(|t| d.units[t].equipment_promotion);
    lying.or(i.promotion_in_stack_prereq.filter(|&pr| d.promotions[pr].equipment))
}

/// Can `u` use an item and keep it (module comment)?
fn carries(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    let info = &g.d.units[unit.unit_type];
    let fighter = info.attack_rating() > 0 || g.unit_stat(u, StatType::Magic) > 0;
    fighter && !info.found && unit.duration == 0 && !unit.death_delay && !crate::magic::raised(g.d, unit.unit_type) && !g.unit_is_city_guard(u)
}

/// Would the rules let `u` take item `pr` once it stands there (`take_equipment_checks`: no engine,
/// no illusion, and nobody a second of the same)? One they refuse walks there for nothing, and
/// after it the next.
fn can_hold(g: &Game, u: UnitId, pr: PromotionType) -> bool {
    let d = g.d;
    let siege = d.ty::<UnitCombatType>("UNITCOMBAT_SIEGE");
    let spell = d.ty::<SpecialUnitType>("SPECIALUNIT_SPELL");
    let illusion = d.ty::<PromotionType>("PROMOTION_ILLUSION");
    let has = &g.units[u].has_promotion;
    !(has[pr]
        || siege.is_some() && g.unit_get_unit_combat_type(u) == siege
        || spell.is_some() && g.unit_get_special_unit_type(u) == spell
        || illusion.is_some_and(|i| has[i]))
}

fn scouts(g: &Game, u: UnitId) -> bool {
    g.units[u].ai_type == Some(UnitAIType::UNITAI_EXPLORE)
}

/// May `u` cast `s`, as far as the choice of an item's taker goes (module comment)? True for any
/// spell that picks up no item. The barbarians take what they stand on.
pub fn may_take(g: &Game, u: UnitId, s: SpellType) -> bool {
    let p = g.units[u].owner;
    let Some(item) = item_of(g.d, s).filter(|_| !g.player_is_barbarian(p)) else { return true };
    if !carries(g, u) {
        return false;
    }
    let here = g.unit_plot(u);
    let key = |o: UnitId| (!scouts(g, o), g.unit_rating(o), std::cmp::Reverse(o));
    let better = g.map.plots[here].units.iter().any(|&o| o != u && g.units[o].owner == p && carries(g, o) && key(o) > key(u) && g.unit_can_cast(o, s, false));
    !better && !(scouts(g, u) && (on_the_way(g, p, here) || fetcher(g, p, here, Some(item), &[]).is_some()))
}

/// Each item and chest of ours on the ground: a unit there takes or opens it, or one is sent for it.
pub fn turn(g: &mut Game, p: PlayerId) {
    let d = g.d;
    let chest = d.ty::<UnitType>("EQUIPMENT_TREASURE");
    let open = d.ty::<SpellType>("SPELL_OPEN_CHEST");
    let lying: Vec<UnitId> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&o| (d.units[g.units[o].unit_type].equipment_promotion.is_some() || chest == Some(g.units[o].unit_type)) && !g.units[o].death_delay)
        .collect();
    let mut sent: Vec<UnitId> = Vec::new();
    for o in lying {
        if !g.units.contains(o) {
            continue;
        }
        let Some(q) = g.unit_plot_opt(o) else { continue };
        let t = g.units[o].unit_type;
        let is_chest = chest == Some(t);
        let spell = if is_chest { open } else { d.spells.keys().find(|&s| d.spells[s].unit_in_stack_prereq == Some(t) && d.spells[s].allow_ai) };
        let Some(spell) = spell else { continue };
        if pick_up(g, p, q, spell, is_chest) || on_the_way(g, p, q) || next_turn(g, p, q, spell, is_chest) {
            continue;
        }
        let Some((u, flags)) = fetcher(g, p, q, d.units[t].equipment_promotion, &sent) else { continue };
        let Some(grp) = g.units[u].group else { continue };
        crate::trace!(g, p, "{} goes for {} at {:?}", d.type_name(g.units[u].unit_type), d.type_name(t), g.map.xy(q));
        g.tel_decision(p, "item", d.type_name(t), if is_chest { "open" } else { "fetch" }, 1, String::new);
        sent.push(u);
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        crate::units::move_to(g, grp, q, flags);
        pick_up(g, p, q, spell, is_chest);
    }
}

/// One of our units on `q` casts `spell`, which takes the item there or opens the chest: the best
/// taker, or the opener worth least. Whether one did.
fn pick_up(g: &mut Game, p: PlayerId, q: PlotIdx, spell: SpellType, chest: bool) -> bool {
    let here = g.map.plots[q].units.iter().copied().filter(|&u| g.units[u].owner == p);
    let caster = if chest {
        here.filter(|&u| opens(g, u) && g.unit_can_cast(u, spell, false)).min_by_key(|&u| (g.unit_rating(u), u))
    } else {
        here.filter(|&u| g.unit_can_cast(u, spell, false)).find(|&u| may_take(g, u, spell))
    };
    let Some(u) = caster else { return false };
    crate::magic::cast(g, u, spell, if chest { "chest" } else { "item" }, 0);
    true
}

/// Does a unit of ours on `q` that has cast this turn take or open what lies there on its next (the
/// second item of a fallen hero)?
fn next_turn(g: &Game, p: PlayerId, q: PlotIdx, spell: SpellType, chest: bool) -> bool {
    g.map.plots[q].units.iter().any(|&u| {
        g.units[u].owner == p && (if chest { opens(g, u) } else { carries(g, u) && !scouts(g, u) }) && g.unit_cast_refusal_fresh(u, spell).is_none()
    })
}

/// May `u` open a chest: a fighter in good health, no hero?
fn opens(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    g.unit_can_fight(u) && !g.unit_is_hero(u) && unit.damage <= MAX_DAMAGE && !unit.death_delay && !g.unit_is_city_guard(u)
}

/// Is a unit of ours walking to `q` under an order?
fn on_the_way(g: &Game, p: PlayerId, q: PlotIdx) -> bool {
    g.players[p].groups.iter().any(|&grp| !g.groups[grp].mission_queue.is_empty() && g.group_plot(grp) != Some(q) && g.group_last_mission_plot(grp) == Some(q))
}

/// Has `u` nothing better to do: alone in its group, whole enough to walk, with no order, no
/// commission, no ship of ours beside it to board, no enemy near, and no city it must hold? A field
/// unit, or a scout.
fn idle(g: &Game, p: PlayerId, u: UnitId) -> bool {
    let unit = &g.units[u];
    let Some(grp) = unit.group else { return false };
    if !unit.ai_type.is_some_and(|r| crate::military::is_army_ai(r) || r == UnitAIType::UNITAI_EXPLORE) || g.unit_is_hero(u) {
        return false;
    }
    if g.groups[grp].units.len() != 1 || !g.groups[grp].mission_queue.is_empty() || !g.group_can_all_move(grp) || g.unit_is_cargo(u) || g.unit_is_held(u) || g.unit_get_immobile_timer(u) > 0 {
        return false;
    }
    if unit.army.is_some_and(|a| g.armies.contains(a) && g.armies[a].commissioned) {
        return false;
    }
    let here = g.unit_plot(u);
    if unit.damage > MAX_DAMAGE || g.map.plots[here].units.iter().any(|&o| g.units[o].owner == p && crate::naval::is_transport_type(&g.d.units[g.units[o].unit_type])) {
        return false;
    }
    if let Some(c) = g.map.plots[here].plot_city.filter(|&c| g.cities[c].owner == p) {
        let others = g.map.plots[here].units.iter().filter(|&&o| o != u && g.units[o].owner == p && g.unit_can_fight(o) && g.units[o].duration == 0 && !g.unit_is_city_guard(o)).count();
        if others < 1 + usize::from(g.city_is_capital(c)) {
            return false;
        }
    }
    crate::production::local_threat(g, p, here, 3) == 0
}

/// The idle unit that goes for `item` (`None`: a chest) on `q`, and the flags of its way there: none
/// while an enemy we know of is near it, or while a raid war closes the way. The one there first; of
/// two, for an item the better fighter, for a chest the one worth less.
fn fetcher(g: &Game, p: PlayerId, q: PlotIdx, item: Option<PromotionType>, sent: &[UnitId]) -> Option<(UnitId, i32)> {
    if g.plot_is_water(q) || crate::production::local_threat(g, p, q, 3) > 0 {
        return None;
    }
    let (x, y) = g.map.xy(q);
    let chest = item.is_none();
    let mut near: Vec<(i32, UnitId)> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| {
            let suits = item.map_or_else(|| opens(g, u), |pr| carries(g, u) && !scouts(g, u) && can_hold(g, u, pr));
            suits && !sent.contains(&u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && g.unit_plot_opt(u).is_some_and(|h| h != q && g.map.plots[h].area == g.map.plots[q].area)
        })
        .map(|u| (g.plot_distance(x, y, g.units[u].x, g.units[u].y), u))
        .filter(|&(dist, _)| dist <= FETCH_TURNS * 3)
        .collect();
    near.sort();
    let mut flood = Flood::default();
    let mut ranked: Vec<(i32, i32, UnitId)> = near
        .into_iter()
        .filter(|&(_, u)| idle(g, p, u))
        .take(FETCH_ASKED)
        .filter_map(|(_, u)| {
            let turns = flood.arrival(g, u, FETCH_TURNS, q)?;
            let rating = g.unit_rating(u);
            Some((turns, if chest { rating } else { -rating }, u))
        })
        .collect();
    ranked.sort();
    ranked.into_iter().find_map(|(_, _, u)| {
        let grp = g.units[u].group?;
        let here = g.unit_plot(u);
        [MOVE_SAFE_TERRITORY, MOVE_NO_ENEMY_TERRITORY]
            .into_iter()
            .find(|&flags| g.group_find_path(grp, here, q, flags).is_some() && !matches!(crate::raid_wars::step(g, p, grp, q, flags), crate::raid_wars::Step::Closed))
            .map(|flags| (u, flags))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casting::castable_spells;
    use crate::testkit::one_landmass_game_of;

    const US: PlayerId = PlayerId(0);

    fn unit(g: &mut Game, name: &str, x: i32, ai: UnitAIType) -> UnitId {
        let t = g.d.t::<UnitType>(name);
        g.player_init_unit(US, t, x, 5, Some(ai), None)
    }

    /// Of a Worker, an expiring Treant, a Warrior and a Champion on an item's plot, the Champion
    /// takes it, whoever is asked first; without a fighter there it stays on the ground.
    #[test]
    fn the_best_fighter_on_the_plot_takes_an_item() {
        let mut g = one_landmass_game_of(23, 2);
        let take = g.d.t::<SpellType>("SPELL_TAKE_ORTHUSS_AXE_UNIT");
        let item = g.d.t::<UnitType>("EQUIPMENT_ORTHUSS_AXE");
        g.player_init_unit(US, item, 8, 5, None, None);
        let worker = unit(&mut g, "UNIT_WORKER", 8, UnitAIType::UNITAI_WORKER);
        let treant = unit(&mut g, "UNIT_TREANT", 8, UnitAIType::UNITAI_ATTACK);
        g.units[treant].duration = 3;
        for u in [worker, treant] {
            assert!(g.unit_can_cast(u, take, false), "the rules allow it");
            assert!(!castable_spells(&g, u).contains(&take));
        }
        let warrior = unit(&mut g, "UNIT_WARRIOR", 8, UnitAIType::UNITAI_ATTACK);
        assert!(castable_spells(&g, warrior).contains(&take));
        let champion = unit(&mut g, "UNIT_CHAMPION", 8, UnitAIType::UNITAI_ATTACK);
        assert!(!castable_spells(&g, warrior).contains(&take) && castable_spells(&g, champion).contains(&take));
        turn(&mut g, US);
        assert!(g.units[champion].has_promotion[g.d.t::<PromotionType>("PROMOTION_ORTHUSS_AXE")]);
    }

    /// An idle Swordsman goes for an item a few plots away and has it on arrival, one unit only; the
    /// scout that stands on it leaves it to him, and takes one no fighter can come for.
    #[test]
    fn an_idle_fighter_fetches_an_item() {
        let mut g = one_landmass_game_of(23, 2);
        let take = g.d.t::<SpellType>("SPELL_TAKE_ORTHUSS_AXE_UNIT");
        let axe = g.d.t::<PromotionType>("PROMOTION_ORTHUSS_AXE");
        let item = g.d.t::<UnitType>("EQUIPMENT_ORTHUSS_AXE");
        g.player_init_unit(US, item, 8, 5, None, None);
        let scout = unit(&mut g, "UNIT_SCOUT", 8, UnitAIType::UNITAI_EXPLORE);
        assert!(castable_spells(&g, scout).contains(&take), "nobody else");
        let near = unit(&mut g, "UNIT_SWORDSMAN", 11, UnitAIType::UNITAI_ATTACK);
        let far = unit(&mut g, "UNIT_SWORDSMAN", 13, UnitAIType::UNITAI_ATTACK);
        assert!(!castable_spells(&g, scout).contains(&take), "the Swordsman comes");
        for _ in 0..4 {
            turn(&mut g, US);
            for u in [near, far] {
                let grp = g.units[u].group.unwrap();
                g.units[u].moves = 0;
                g.group_do_turn(grp);
                g.group_auto_mission(grp);
            }
            assert!(!castable_spells(&g, scout).contains(&take), "he is on his way");
        }
        turn(&mut g, US);
        assert!(g.units[near].has_promotion[axe]);
        assert_eq!(g.units[far].x, 13, "one is enough");
    }

    /// A Catapult, which the rules let take no item, is not sent for one; a Swordsman near it is, but
    /// not while he is badly hurt.
    #[test]
    fn no_engine_and_no_wounded_unit_is_sent_for_an_item() {
        let mut g = one_landmass_game_of(23, 2);
        let item = g.d.t::<UnitType>("EQUIPMENT_ORTHUSS_AXE");
        g.player_init_unit(US, item, 8, 5, None, None);
        let engine = unit(&mut g, "UNIT_CATAPULT", 9, UnitAIType::UNITAI_ATTACK_CITY);
        let hurt = unit(&mut g, "UNIT_SWORDSMAN", 11, UnitAIType::UNITAI_ATTACK);
        g.units[hurt].damage = 60;
        turn(&mut g, US);
        assert_eq!((g.units[engine].x, g.units[hurt].x), (9, 11));
        g.units[hurt].damage = 0;
        turn(&mut g, US);
        assert_eq!(g.units[engine].x, 9);
        assert!(g.units[hurt].x < 11, "the Swordsman goes");
    }

    /// Two items on one plot (a hero fell there): the unit that takes the first takes the second on
    /// its next turn, and nobody else walks there for it.
    #[test]
    fn a_second_item_waits_for_the_unit_beside_it() {
        let mut g = one_landmass_game_of(23, 2);
        for name in ["EQUIPMENT_ORTHUSS_AXE", "EQUIPMENT_JADE_TORC"] {
            let t = g.d.t::<UnitType>(name);
            g.player_init_unit(US, t, 8, 5, None, None);
        }
        let there = unit(&mut g, "UNIT_CHAMPION", 8, UnitAIType::UNITAI_ATTACK);
        let other = unit(&mut g, "UNIT_SWORDSMAN", 11, UnitAIType::UNITAI_ATTACK);
        let held = |g: &Game| ["PROMOTION_ORTHUSS_AXE", "PROMOTION_JADE_TORC"].iter().filter(|n| g.units[there].has_promotion[g.d.t::<PromotionType>(n)]).count();
        turn(&mut g, US);
        assert_eq!((held(&g), g.units[other].x), (1, 11));
        g.units[there].has_casted = false;
        turn(&mut g, US);
        assert_eq!((held(&g), g.units[other].x), (2, 11));
    }

    /// A chest of ours is opened: by the Warrior sent to it, not by the hero nearer to it.
    #[test]
    fn a_chest_is_fetched_and_opened() {
        let mut g = one_landmass_game_of(23, 2);
        let t = g.d.t::<UnitType>("EQUIPMENT_TREASURE");
        let chest = g.player_init_unit(US, t, 8, 5, None, None);
        let hero = unit(&mut g, "UNIT_CHAMPION", 9, UnitAIType::UNITAI_ATTACK);
        g.unit_set_has_promotion(hero, g.d.t::<PromotionType>("PROMOTION_HERO"), true);
        let warrior = unit(&mut g, "UNIT_WARRIOR", 7, UnitAIType::UNITAI_ATTACK);
        turn(&mut g, US);
        assert!(!g.units.contains(chest) || g.units[chest].death_delay, "opened");
        assert_eq!((g.units[warrior].x, g.units[hero].x), (8, 9));
    }
}
