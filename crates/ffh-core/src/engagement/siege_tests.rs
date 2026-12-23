//! A city's guards in its battles and under its bombards (docs/SIEGES.md; `siege.rs`, `stats.rs`,
//! `squads.rs`, `apply.rs`), in a world built by hand: the guards are made by hand, whatever the
//! city had.

use super::*;
use crate::engagement::arrange::Place;
use crate::engagement::engage::{EngageOrder, Setup};
use crate::engagement::formation::Side;
use crate::engagement::pick::WarTest;
use crate::engagement::report::TermSource;
use crate::engagement::squads::FieldSquad;
use crate::engagement::stats::HitCtx;
use crate::setup::GameSetup;

/// A duel map, players 0 and 1 at war; `from` and `to` two unowned flat grassland plots side by
/// side, a city of player 1 on `to` whose total defence is `DEFENSE`, with no guard.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    from: PlotIdx,
    to: PlotIdx,
    city: CityId,
}

const DEFENSE: i32 = 60;

fn world() -> World {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        !g.plot_is_water(p) && !g.plot_is_peak(p) && !g.plot_is_hills(p) && plot.units.is_empty() && plot.owner.is_none() && plot.feature_type.is_none() && plot.improvement_type.is_none()
    };
    let (from, to) = g
        .map
        .plot_ids()
        .filter(|&p| flat(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            (flat(&g, q) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST))).then_some((p, q))
        })
        .expect("two flat plots side by side");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for p in [from, to] {
        g.map.plots[p].terrain_type = Some(grass);
    }
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (x, y) = g.map.xy(to);
    let city = g.player_init_city(p1, x, y, true, true);
    let total = g.city_total_defense(city, false);
    g.cities[city].building_defense += DEFENSE - total;
    assert_eq!(g.city_guard_defense(city), DEFENSE);
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_declare_war(t0, t1, false, None);
    let mut w = World { g, p0, p1, from, to, city };
    w.guards("UNIT_TOWN_GUARD", 0);
    w
}

impl World {
    fn unit(&mut self, owner: PlayerId, name: &str, at: PlotIdx) -> UnitId {
        let (x, y) = self.g.map.xy(at);
        let ty = self.g.d.t::<UnitType>(name);
        let u = self.g.player_init_unit(owner, ty, x, y, None, None);
        self.g.player_army_sync(owner);
        u
    }

    /// The city's guards made `n` units of type `name` (the guards it had are removed).
    fn guards(&mut self, name: &str, n: usize) -> Vec<UnitId> {
        for u in self.g.city_guard_units(self.city) {
            self.g.unit_kill(u, false, None);
        }
        let (x, y) = self.g.map.xy(self.to);
        let ty = self.g.d.t::<UnitType>(name);
        let made: Vec<UnitId> = (0..n).map(|_| self.g.player_init_unit(self.p1, ty, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None)).collect();
        assert_eq!(self.g.city_guard_units(self.city), made);
        made
    }

    fn ctx(&self) -> HitCtx {
        HitCtx::new(self.from, self.to)
    }

    /// The set-up of player 0's attack from `from` on `to`.
    fn setup(&self) -> Setup {
        let g = &self.g;
        let ctx = self.ctx();
        let slots = g.engage_slots(&ctx);
        let pool = g.engage_attackers(self.p0, self.from, self.to, WarTest::AtWar);
        let att = g.engage_auto_formation(&pool, Side::Attacker, &slots, &ctx);
        let force: Vec<UnitId> = att.iter().map(|p| p.unit).collect();
        let candidates = g.engage_defenders(self.to, self.p0, &force, WarTest::AtWar);
        g.engage_setup(ctx, slots, att, candidates, &[]).expect("a battle")
    }

    /// A squad of the defenders made by hand: `units` in the auto formation's cells.
    fn squad(&self, units: &[UnitId]) -> FieldSquad {
        let ctx = self.ctx();
        let places = self.g.engage_auto_formation(units, Side::Defender, &self.g.engage_squad_slots(), &ctx);
        FieldSquad { squad: None, owner: self.p1, body: crate::army::SquadBody::Loose, number: 0, places }
    }
}

/// A guard (`only_defensive`, `DOMAIN_IMMOBILE`) is a defender like any unit: a candidate of the
/// attack, placed by the auto formation in a row it acts from, never fodder; and an attack on a
/// city held by its guards alone is an attack, not a walk-in.
#[test]
fn a_guard_defends_from_its_row() {
    let mut w = world();
    let (p0, from, to) = (w.p0, w.from, w.to);
    for (name, row) in [("UNIT_TOWN_GUARD", 0), ("UNIT_WALL_GUARD", 1)] {
        let guards = w.guards(name, 5);
        let axe = w.unit(p0, "UNIT_AXEMAN", from);
        assert!(w.g.unit_can_move_into(axe, to, true, false, false), "{name}: the guards are visible enemy defenders");
        assert!(!w.g.unit_can_move_into(axe, to, false, false, false), "{name}: no walk-in");
        let cands = w.g.engage_defenders(to, p0, &[axe], WarTest::AtWar);
        assert_eq!(cands, guards, "{name}");
        let s = w.setup();
        // (How many fight is the squad layout's: `army/squad.rs`.)
        assert!(s.of(Side::Defender).len() > 0 && s.of(Side::Defender).all(|i| guards.contains(&s.units[i])), "{name}: the guards fight");
        assert!(s.of(Side::Defender).any(|i| s.places[i].1 == row), "{name}: in its first row");
        for i in s.of(Side::Defender) {
            let f = &s.fighters[i];
            assert!(f.actions[s.places[i].1 as usize].count > 0, "{name}: it acts from its row");
            assert!(!f.fodder, "{name}: no unit is made from killing a guard");
        }
        w.g.unit_kill(axe, false, None);
    }
}

/// The defending squad (docs/ENGAGEMENTS.md, "Squads"): a squad made only of guards defends only
/// when no other squad can; a squad with a soldier is no guards' squad.
#[test]
fn the_guards_defend_last() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let guards = w.guards("UNIT_WALL_GUARD", 5);
    assert_eq!(w.g.cities[w.city].owner, p1);
    let warrior = w.unit(p1, "UNIT_WARRIOR", to);
    let axe = w.unit(p0, "UNIT_AXEMAN", from);
    let ctx = w.ctx();
    let slots = w.g.engage_slots(&ctx);
    let att = vec![Place { unit: axe, lane: 1, row: 0 }];
    let mut candidates = guards.clone();
    candidates.push(warrior);
    let pick = |w: &World, squads: &[FieldSquad]| w.g.engage_pick_defending_squad(&ctx, &slots, &att, &candidates, squads);
    // The guards' squad first in order, a weak soldier after it: the soldier fights.
    let squads = vec![w.squad(&guards), w.squad(&[warrior])];
    assert_eq!(pick(&w, &squads), 1);
    // Only guards: they fight.
    let only = vec![w.squad(&guards)];
    assert_eq!(pick(&w, &only), 0);
    // A squad of guards and a soldier is a soldiers' squad: it may fight, and the choice is the
    // ordinary one among the squads that may.
    let mixed = vec![w.squad(&guards), w.squad(&[guards[0], warrior])];
    assert_eq!(pick(&w, &mixed), 1);
    // (The real fight builds these squads from the squad layout: `army/squad.rs`.)
}

/// A guard's max HP, defence and magic defence grow with its city's defence; nothing else of it
/// does, and a guard of no city (or against a missile, whose Dv counts the city's defence in the
/// plot's) does not grow.
#[test]
fn a_guards_hp_and_defence_grow_with_its_city() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let guard = w.guards("UNIT_TOWN_GUARD", 1)[0];
    let axe = w.unit(p0, "UNIT_AXEMAN", from);
    let d = w.g.d;
    let ty = w.g.units[guard].unit_type;
    let sheet = |s: StatType| d.unit_stat(ty, s);
    assert_eq!(w.g.unit_guard_growth(guard), DEFENSE);
    assert_eq!(w.g.unit_engage_max_hp(guard), sheet(StatType::Hp) * (100 + DEFENSE) / 100);
    assert_eq!(w.g.engage_magic_x100(guard, false), sheet(StatType::MagicDefense) * 10 * (100 + DEFENSE) / 100);
    let ctx = w.ctx();
    let dv = w.g.engage_stat(guard, Some(axe), Side::Defender, false, &ctx);
    assert!(dv.terms.contains(&crate::engagement::report::Term { src: TermSource::CityDefense, pct: DEFENSE }), "{:?}", dv.terms);
    let pair = w.g.engage_hit(axe, guard, Side::Attacker, &ctx);
    assert_eq!(pair.dv, dv.total_x100);
    let a = w.g.engage_stat(guard, Some(axe), Side::Defender, true, &ctx);
    assert!(!a.terms.iter().any(|t| t.src == TermSource::CityDefense), "not on its attack");
    // The city's defence changes: its damage stays a percent.
    w.g.units[guard].damage = 50;
    w.g.cities[w.city].building_defense += 40;
    assert_eq!(w.g.unit_engage_max_hp(guard), sheet(StatType::Hp) * (100 + DEFENSE + 40) / 100);
    assert_eq!(w.g.units[guard].damage, 50);
    // A missile's strike: the city's defence counts once, in the plot's own defence.
    let missile = HitCtx::missile(from, w.to);
    let dv = w.g.engage_stat(guard, Some(axe), Side::Defender, false, &missile);
    assert_eq!(dv.terms.iter().filter(|t| t.src == TermSource::CityDefense).count(), 0, "{:?}", dv.terms);
    // A guard type standing in no city of its owner: no growth.
    let stray = w.unit(p0, "UNIT_TOWN_GUARD", from);
    assert_eq!(w.g.unit_guard_city(stray), None);
    assert_eq!(w.g.unit_engage_max_hp(stray), sheet(StatType::Hp));
    // The battle's fighter has the grown HP.
    let s = w.setup();
    let i = s.units.iter().position(|&u| u == guard).expect("committed");
    assert_eq!(s.fighters[i].max_hp, w.g.unit_engage_max_hp(guard));
}

/// No XP for or from a guard: the attackers that kill guards gain none, and a guard gains none.
#[test]
fn no_xp_for_or_from_a_guard() {
    let mut w = world();
    let (p0, from, to) = (w.p0, w.from, w.to);
    let guards = w.guards("UNIT_TOWN_GUARD", 3);
    for &u in &guards {
        w.g.units[u].damage = 90;
    }
    let attackers: Vec<UnitId> = (0..4).map(|_| w.unit(p0, "UNIT_CHAMPION", from)).collect();
    let out = w.g.engage(EngageOrder { p: p0, from, to, launcher: None, squad: None, forced: None, log: Some(false), surprise: false }).expect("a battle");
    let r = w.g.battle_report(out.report).expect("a report");
    assert!(r.sides[1].fallen > 0, "a guard fell");
    for u in attackers.into_iter().filter(|&u| w.g.units.contains(u)) {
        assert_eq!((w.g.units[u].experience, w.g.units[u].xp_carry), (0, 0), "no XP from killing guards");
    }
    for u in guards.into_iter().filter(|&u| w.g.units.contains(u)) {
        assert_eq!((w.g.units[u].experience, w.g.units[u].xp_carry), (0, 0), "a guard gains no XP");
    }
}

/// Slower XP and an experience percent (Withered's) halve a squad's shares of its kills, small as
/// they are, and leave its owner's Great General experience whole (F1960).
#[test]
fn the_xp_percentages_hold_for_shared_kills() {
    // The same battle each time: each unit's gain in hundredths, and its owner's points.
    let fight = |slower: bool, percent: i32| {
        let mut w = world();
        let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
        for _ in 0..4 {
            let u = w.unit(p1, "UNIT_WARRIOR", to);
            w.g.units[u].damage = 90;
        }
        let squad: Vec<UnitId> = (0..5).map(|_| w.unit(p0, "UNIT_CHAMPION", from)).collect();
        let g = &mut w.g;
        g.setup.options[GameOptionType::GAMEOPTION_SLOWER_XP] = slower;
        for &u in &squad {
            g.units[u].experience_percent = percent;
        }
        g.engage(EngageOrder { p: p0, from, to, launcher: None, squad: None, forced: None, log: Some(false), surprise: false }).expect("a battle");
        let gains: Vec<i32> = squad.iter().map(|&u| if g.units.contains(u) { g.units[u].experience * 100 + g.units[u].xp_carry } else { 0 }).collect();
        (gains, g.players[p0].combat_experience)
    };
    let (full, points) = fight(false, 0);
    assert!(points > 0, "a kill");
    assert_eq!(full.iter().sum::<i32>(), points * 100, "every point shared counts for the owner");
    for (half, half_points) in [fight(true, 0), fight(false, -50)] {
        assert_eq!(half_points, points);
        for (h, f) in half.iter().zip(&full) {
            // (Each of at most four shares is rounded down to a hundredth.)
            assert!((0..=4).contains(&(f / 2 - h)), "{half:?} of {full:?}");
        }
    }
}

/// `damage_vs_guards`: a siege engine's hits deal its percent more to a city guard, and not to
/// other units.
#[test]
fn siege_engines_deal_more_to_guards() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let guard = w.guards("UNIT_TOWN_GUARD", 1)[0];
    let warrior = w.unit(p1, "UNIT_WARRIOR", to);
    let cat = w.unit(p0, "UNIT_CATAPULT", from);
    assert_eq!(w.g.unit_damage_vs_guards(cat), 100);
    let pct = |w: &World, t: UnitId, more: i32| {
        let up = w.g.unit_engage_damage_vs(cat, w.g.unit_get_unit_combat_type(t)) + more;
        let down = w.g.unit_engage_resist_vs(t, w.g.unit_get_unit_combat_type(cat));
        (100 + up).max(0) * (100 - down).max(0) / 100
    };
    assert_eq!(w.g.engage_pair_pct(cat, guard), pct(&w, guard, 100));
    assert_eq!(w.g.engage_pair_pct(cat, warrior), pct(&w, warrior, 0));
    assert_eq!(w.g.engage_hit(cat, guard, Side::Attacker, &w.ctx()).pct, pct(&w, guard, 100));
}

/// The map bombard (docs/SIEGES.md): each guard takes the bombard rate less the walls' bombard
/// defence, in percent of its max HP, and can die of it; each soldier takes half, never below the
/// floor; the city stays bombardable while a guard lives or a soldier is above the floor.
#[test]
fn a_bombard_hits_the_guards_whole_and_the_soldiers_by_half() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let c = w.city;
    let walls = w.g.d.t::<BuildingType>("BUILDING_WALLS");
    w.g.city_set_num_real_building(c, walls, 1);
    let guards = w.guards("UNIT_WALL_GUARD", 2);
    let warrior = w.unit(p1, "UNIT_WARRIOR", to);
    let cat = w.unit(p0, "UNIT_CATAPULT", from);
    w.g.players[p0].turn_active = true;
    let bdef = w.g.cities[c].building_bombard_defense;
    assert!(bdef > 0, "the walls defend against bombards");
    let pct = w.g.unit_bombard_rate(cat) * (100 - bdef) / 100;
    assert!(w.g.city_is_bombardable(c, Some(cat)));
    assert!(w.g.unit_bombard(cat));
    for &u in &guards {
        assert_eq!(w.g.units[u].damage, pct, "the guards: the whole rate less the walls'");
    }
    assert_eq!(w.g.units[warrior].damage, pct / 2, "a soldier: half");
    // A guard near death dies of a bombard; a soldier stops at the floor.
    w.g.units[guards[0]].damage = 100 - pct / 2;
    let floor = 100 - w.g.d.defines.siege_bombard_floor_percent;
    w.g.units[warrior].damage = floor - 1;
    let (hit, hurt) = w.g.city_bombard_damage(c, cat, pct);
    assert_eq!((hit, hurt), (2, 1));
    assert!(!w.g.units.contains(guards[0]) || w.g.unit_is_dead(guards[0]), "a bombard can kill a guard");
    assert_eq!(w.g.units[warrior].damage, floor, "never below the floor");
    // The last guard gone, the soldier at the floor: nothing left to hurt.
    w.g.unit_kill(guards[1], false, None);
    assert!(!w.g.city_bombard_hurts(c, cat));
    assert!(!w.g.city_is_bombardable(c, Some(cat)));
}
