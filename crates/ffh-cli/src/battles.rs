//! `ffh battles FILE [--runs N] [--seed S]`: staged engagements for balance work
//! (docs/ENGAGEMENTS.md, "Balance lab"). Each line of FILE is one matchup; each is fought `--runs`
//! times through the rules' own entry (`group_attack_force`, no squad named: the strongest), from
//! a save of the staged world with the sync RNG reseeded per run, and printed as one JSON line of
//! totals.
//!
//! A line: `name | ATTACKERS | DEFENDERS | GROUND`, `#` starts a comment. ATTACKERS and DEFENDERS
//! are comma-separated `[N*]UNIT[+PROMOTION]..[:LEVEL][@ROW]` (the `UNIT_` and `PROMOTION_`
//! prefixes may be left out; `:LEVEL` sets the units' level, without the promotions it would have
//! earned: name those); an attacker's `@front`, `@middle` or `@rear` suffix moves it to that row
//! of its squad, as its owner would by hand (`squad_move`: the squad becomes hand-set): to a free
//! cell of the row, the centre lane first, else swapping with a unit there that is not large and
//! that no earlier suffix put in that row; not for large units (a defender's suffix is ignored:
//! the defenders stand in the auto formation). GROUND is space-separated words: `open`
//! (the default: flat grassland, no feature), `forest`, `hills`, `river` (a river between the two
//! plots: the attackers cross it, so their units that do not cross rivers freely wade), `city` (the
//! defender's city, size 6, without its guards: the rules found a city with its guard squad,
//! docs/SIEGES.md, which the lab removes so that a line measures the units it names), `walls` (a
//! city with Walls), `palisade` (a city with a Palisade), `guards` (a city that keeps its guard squad: five guards of its wall type,
//! grown by its defence, fighting after the named defenders; with it DEFENDERS may be `-`, none),
//! `fort:N` (the defenders' fortify turns), `dmg:N` (every unit's
//! damage, percent), `waves:N` (up to N attack orders in the turn, until the plot falls; below),
//! `bombard:N` (N turns of siege first: each attacker that can bombard does, then the attackers'
//! attacks and moves are reset; the defenders do not heal, as in a besieged city), `imp:NAME` (the
//! defended plot's improvement, `IMPROVEMENT_` prefix optional: a card's Cairn), `press:N` (an
//! assault, docs/ENGAGEMENTS.md: after a battle at a city that did not take it, the squad that
//! fought presses on, attacking again while the rule allows it and the plot has not fallen, up to
//! N battles in the run; with `waves:M` too, a wave order follows once the squad cannot press on,
//! up to M of them, and the run ends at the larger of N and M battles). The JSON's `waves` counts
//! every battle of the runs, `pressed` those that pressed on.
//!
//! **Squads** (docs/ENGAGEMENTS.md, "Squads"; since 2026-11-21 a battle is one squad against one
//! squad). Each side stands as a player's army would: its army units (whatever
//! `unit_is_army_unit` accepts) form one army, or, for the defenders of `city` and `walls`, stay
//! their city's garrison (an army unit in its owner's city in no army is in the garrison); every
//! squad on the plot is auto-sorted (`squad_auto_sort`: as few squads as hold the units, each body
//! apart, guards dealt first so each squad has a front); then the units of no body (heroes,
//! summons, animals; mages and recon units while they are not army units) that the arrival rule
//! left in a squad of their own are moved into the army's or garrison's squads with room and the
//! squads sorted again. So a side of up to 5 places is one squad, a side of 6 to 10 two, and so
//! on, whichever of its units are army units. One order commits one squad: the attacker's
//! strongest among the units that can still attack, against the defending squad the rules pick
//! (of those that fought the fewest battles this turn, the best). With `waves:N` each order after
//! the first commits the strongest squad of the attackers that have not attacked yet (a whole
//! squad attacked in each earlier order), and the defenders field a squad that has not fought yet
//! while they have one; the run ends when the plot falls, no attacker can attack, or after N
//! orders. With one squad a side (5 places or fewer), `waves` changes nothing.
//!
//! The world is a duel map, players 0 (attacker) and 1 (defender) at war, no controllers. Every
//! unit keeps only its unit type's free promotions and the ones the line names (the civs' races and
//! the leaders' traits are stripped), and no weapons, so a line is the same battle whatever civs
//! the map drew.
//!
//! The JSON's counts are fighter-battles summed over the runs and their orders: a side's
//! `committed` counts its own units in its squad (a city's guards among them, at no cost: they
//! are never trained); `reserve` the units of the battle in none of its squads (the side's other
//! squads, the defenders' candidates not fielded, units a kill created that did not enter the
//! field); `squads` the squads each side stands in as staged; `used` the places its squads filled;
//! `slots` and `lanes` are the squad's cap and lanes (5 and 3 a battle); a type's `rows` the rows
//! it fought in.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::report::{BattleReport, LogEvent, LogFate};
use ffh_core::army::{SquadBody, SquadDest, SQUAD_LANES};
use ffh_core::engagement::WarTest;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::rng::Rng;
use ffh_core::setup::GameSetup;
use ffh_data::*;

struct Stack {
    ty: UnitType,
    promos: Vec<PromotionType>,
    n: usize,
    row: Option<u8>,
    level: Option<i32>,
}

struct Spec {
    name: String,
    att: Vec<Stack>,
    def: Vec<Stack>,
    forest: bool,
    hills: bool,
    river: bool,
    city: bool,
    walls: bool,
    palisade: bool,
    /// The city keeps its guard squad (module comment).
    guards: bool,
    fort: i32,
    dmg: i32,
    waves: usize,
    press: usize,
    bombard: usize,
    improvement: Option<ImprovementType>,
}

fn parse_stacks(d: &GameData, s: &str) -> Result<Vec<Stack>, String> {
    let mut out = Vec::new();
    if s.trim() == "-" {
        return Ok(out);
    }
    for item in s.split(',').map(str::trim).filter(|x| !x.is_empty()) {
        let (n, rest) = match item.split_once('*') {
            Some((n, r)) => (
                n.trim()
                    .parse::<usize>()
                    .map_err(|_| format!("bad count in {item:?}"))?,
                r.trim(),
            ),
            None => (1, item),
        };
        let (rest, row) = match rest.split_once('@') {
            Some((r, "front")) => (r, Some(0)),
            Some((r, "middle")) => (r, Some(1)),
            Some((r, "rear")) => (r, Some(2)),
            Some(_) => return Err(format!("bad row in {item:?}")),
            None => (rest, None),
        };
        let (rest, level) = match rest.split_once(':') {
            Some((r, l)) => (r, Some(l.trim().parse::<i32>().map_err(|_| format!("bad level in {item:?}"))?)),
            None => (rest, None),
        };
        let mut parts = rest.split('+').map(str::trim);
        let uname = parts.next().unwrap_or("");
        let uname = if uname.starts_with("UNIT_") {
            uname.to_string()
        } else {
            format!("UNIT_{uname}")
        };
        let ty = d
            .ty::<UnitType>(&uname)
            .ok_or_else(|| format!("unknown unit {uname}"))?;
        let mut promos = Vec::new();
        for p in parts {
            let pname = if p.starts_with("PROMOTION_") {
                p.to_string()
            } else {
                format!("PROMOTION_{p}")
            };
            promos.push(
                d.ty::<PromotionType>(&pname)
                    .ok_or_else(|| format!("unknown promotion {pname}"))?,
            );
        }
        out.push(Stack { ty, promos, n, row, level });
    }
    Ok(out)
}

fn parse_line(d: &GameData, line: &str) -> Result<Option<Spec>, String> {
    let line = line.split('#').next().unwrap_or("").trim();
    if line.is_empty() {
        return Ok(None);
    }
    let f: Vec<&str> = line.split('|').map(str::trim).collect();
    if f.len() < 3 {
        return Err(format!(
            "want `name | attackers | defenders | ground`: {line:?}"
        ));
    }
    let mut s = Spec {
        name: f[0].to_string(),
        att: parse_stacks(d, f[1])?,
        def: parse_stacks(d, f[2])?,
        forest: false,
        hills: false,
        river: false,
        city: false,
        walls: false,
        palisade: false,
        guards: false,
        fort: 0,
        dmg: 0,
        waves: 1,
        press: 0,
        bombard: 0,
        improvement: None,
    };
    for w in f.get(3).copied().unwrap_or("").split_whitespace() {
        match w {
            "open" => {}
            "forest" => s.forest = true,
            "hills" => s.hills = true,
            "river" => s.river = true,
            "city" => s.city = true,
            "walls" => {
                s.city = true;
                s.walls = true;
            }
            "palisade" => {
                s.city = true;
                s.palisade = true;
            }
            "guards" => {
                s.city = true;
                s.guards = true;
            }
            _ => {
                if let Some(n) = w.strip_prefix("fort:") {
                    s.fort = n.parse().map_err(|_| format!("bad {w}"))?;
                } else if let Some(n) = w.strip_prefix("bombard:") {
                    s.bombard = n.parse().map_err(|_| format!("bad {w}"))?;
                } else if let Some(n) = w.strip_prefix("press:") {
                    s.press = n.parse().map_err(|_| format!("bad {w}"))?;
                } else if let Some(n) = w.strip_prefix("waves:") {
                    s.waves = n.parse().map_err(|_| format!("bad {w}"))?;
                } else if let Some(n) = w.strip_prefix("dmg:") {
                    s.dmg = n.parse().map_err(|_| format!("bad {w}"))?;
                } else if let Some(n) = w.strip_prefix("imp:") {
                    let name = if n.starts_with("IMPROVEMENT_") { n.to_string() } else { format!("IMPROVEMENT_{n}") };
                    s.improvement = Some(d.ty::<ImprovementType>(&name).ok_or_else(|| format!("unknown improvement {name}"))?);
                } else {
                    return Err(format!("unknown ground word {w:?}"));
                }
            }
        }
    }
    Ok(Some(s))
}

/// The staged world of `s` (module comment, "Squads"): the game, the attacking and defended
/// plots, an attacker.
fn stage(s: &Spec) -> (Game, PlotIdx, PlotIdx, UnitId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    // Both sides the Bannor: squads of the full size (the Doviello's hold one fewer).
    let bannor = d.t::<CivilizationType>("CIVILIZATION_BANNOR");
    for slot in setup.players.iter_mut().take(2) {
        slot.civ = Some(bannor);
        slot.leader = d.leader_heads.keys().find(|&l| d.civilizations[bannor].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        !g.plot_is_water(p)
            && !g.plot_is_peak(p)
            && !g.plot_is_hills(p)
            && plot.units.is_empty()
            && plot.owner.is_none()
            && plot.feature_type.is_none()
            && plot.improvement_type.is_none()
            && g.plot_defense_modifier(p, None, false) == 0
    };
    let (from, to) = g
        .map
        .plot_ids()
        .filter(|&p| flat(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            (flat(&g, q) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST)))
                .then_some((p, q))
        })
        .expect("two flat plots side by side");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    g.map.plots[from].terrain_type = Some(grass);
    g.map.plots[to].terrain_type = Some(grass);
    if s.forest {
        g.map.plots[to].feature_type = Some(d.t::<FeatureType>("FEATURE_FOREST"));
    }
    if s.hills {
        g.map.plots[to].plot_type = PlotType::PLOT_HILLS;
    }
    if let Some(i) = s.improvement {
        g.map.plots[to].improvement_type = Some(i);
    }
    if s.river {
        // A river along the attackers' plot's east edge, between it and the defended plot.
        g.plot_set_w_of_river(from, true, Some(CardinalDirectionType::CARDINALDIRECTION_SOUTH));
        assert!(g.plot_is_river_crossing(from, Some(DirectionType::DIRECTION_EAST)), "a river between the plots");
    }
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    for t in [t0, t1] {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t, d.t::<TechType>(tech), true, None, false, false);
        }
    }
    g.team_declare_war(t0, t1, false, None);
    g.players[p1].human = true; // the battle log is written for a human's battle
    if s.city {
        let (x, y) = g.map.xy(to);
        let c = g.player_init_city(p1, x, y, true, true);
        // Strip the capital's free Palace so `city guards` and `palisade guards` test Town/Palisade Guards.
        let palace_cls = d.t::<BuildingClassType>("BUILDINGCLASS_PALACE");
        let palaces: Vec<BuildingType> = d.buildings.keys().filter(|&b| d.buildings[b].building_class_type == Some(palace_cls) && g.cities[c].num_real_building[b] > 0).collect();
        for b in palaces {
            g.city_set_num_real_building(c, b, 0);
        }
        g.city_set_population(c, 6);
        for (on, name) in [(s.palisade, "BUILDING_PALISADE"), (s.walls, "BUILDING_WALLS")] {
            if on {
                let b = d.t::<BuildingType>(name);
                g.city_set_num_real_building(c, b, 1);
            }
        }
        if s.guards {
            // The squad of the city's guard type (its wall's), whole unless `dmg:N`.
            g.city_sync_guard_type(c);
            g.city_fill_guards(c);
            for u in g.city_guard_units(c) {
                g.units[u].damage = s.dmg;
            }
        } else {
            g.city_remove_guards(c);
        }
    }
    let mut first = None;
    for (owner, at, stacks) in [(p0, from, &s.att), (p1, to, &s.def)] {
        let (x, y) = g.map.xy(at);
        let mut made = Vec::new();
        let mut rows = Vec::new();
        for st in stacks {
            for _ in 0..st.n {
                let u = g.player_init_unit(owner, st.ty, x, y, None, None);
                let own = &d.units[st.ty].free_promotions;
                for p in d.promotions.keys() {
                    if g.units[u].has_promotion[p] && !own[p] {
                        g.unit_set_has_promotion(u, p, false);
                    }
                }
                // Through the rules, so that a primary grows for each level.
                if let Some(l) = st.level {
                    g.unit_set_level(u, l);
                }
                for &p in &st.promos {
                    g.unit_set_has_promotion(u, p, true);
                }
                g.units[u].damage = s.dmg;
                made.push(u);
                // (The defenders' suffixes are ignored: theirs is the auto formation.)
                if let (true, Some(r)) = (owner == p0, st.row) {
                    rows.push((u, r));
                }
            }
        }
        form_side(&mut g, owner, at, &made);
        set_rows(&mut g, owner, at, &rows);
        // After the forming, whatever groups the units joined: the defenders' fortification.
        if owner == p1 && s.fort > 0 {
            for &u in &made {
                g.unit_set_fortify_turns(u, s.fort);
            }
        }
        if owner == p0 {
            first = made.first().copied();
        }
    }
    (g, from, to, first.expect("an attacker"))
}

/// Forms one side's units on `at` into squads as a player's stand (module comment, "Squads"):
/// outside a city of its owner, its army units (whatever `unit_is_army_unit` accepts) are one
/// army; in its own city they stay the city's garrison. The units that are no army units (heroes,
/// summons, animals) arrive in those squads by the layout rule (a squad of their own where none
/// has room). Then every squad on the plot is auto-sorted, each body apart: as few squads as hold
/// the units, each with a front.
fn form_side(g: &mut Game, owner: PlayerId, at: PlotIdx, made: &[UnitId]) {
    let own_city = g.map.plots[at].plot_city.is_some_and(|c| g.cities[c].owner == owner);
    let army: Vec<UnitId> = made.iter().copied().filter(|&u| g.unit_is_army_unit(u)).collect();
    if !own_city && army.len() > 1 {
        g.army_form(owner, &army).expect("an army");
    }
    g.player_army_sync(owner);
    sort_all(g, owner, at);
    // The units of no body that stand in squads of their own (a squad's best row was full when
    // they arrived) are moved by hand into the army's or garrison's squads with room, as a player
    // puts a hero into his army's squad; those with no room stay a squad of their own. So the side
    // stands in as few squads as hold it whatever units are army units, and a second sort deals
    // the army's units evenly again.
    let loose: Vec<UnitId> = made.iter().copied().filter(|&u| g.units.contains(u) && g.unit_squad_body(u) == SquadBody::Loose).collect();
    let mut moved = false;
    for u in loose {
        let layouts = g.squad_layouts_at(owner, at);
        if layouts.iter().any(|l| l.body != SquadBody::Loose && l.cell_of(u).is_some()) {
            continue;
        }
        for s in layouts.iter().filter(|l| l.body != SquadBody::Loose).filter_map(|l| l.squad) {
            if g.squad_move(owner, u, SquadDest::Squad(s), None).is_ok() {
                moved = true;
                break;
            }
        }
    }
    if moved {
        sort_all(g, owner, at);
    }
}

/// Auto-sorts every squad of `owner` on `at` (each body apart).
fn sort_all(g: &mut Game, owner: PlayerId, at: PlotIdx) {
    let ids: Vec<SquadId> = g.squad_layouts_at(owner, at).iter().filter_map(|l| l.squad).collect();
    if !ids.is_empty() {
        g.squad_auto_sort(owner, &ids).expect("sorted");
    }
}

/// The attackers' `@front|@middle|@rear` suffixes (module comment), applied as its owner would move
/// the units by hand (`squad_move`, which makes the squad hand-set): each unit, in the line's
/// order, to the first free cell of that row in its own squad (the centre lane first), else
/// swapping with a unit there that is not large and that no earlier suffix put in that row. A
/// large unit, or a row with neither, stays as it is.
fn set_rows(g: &mut Game, owner: PlayerId, at: PlotIdx, rows: &[(UnitId, u8)]) {
    for (k, &(u, r)) in rows.iter().enumerate() {
        if !g.units.contains(u) || g.unit_engage_large(u) {
            continue;
        }
        let layouts = g.squad_layouts_at(owner, at);
        let Some(l) = layouts.iter().find(|l| l.cell_of(u).is_some()) else { continue };
        let (Some(s), Some(cell)) = (l.squad, l.cell_of(u)) else { continue };
        if cell / SQUAD_LANES == r {
            continue;
        }
        let cells = [1u8, 0, 2].map(|lane| r * SQUAD_LANES + lane);
        let free = cells.iter().copied().find(|&c| l.cells[c as usize].is_none());
        let swap = cells.iter().copied().find(|&c| {
            l.cells[c as usize].is_some_and(|o| !g.unit_engage_large(o) && !rows[..k].iter().any(|&(v, rr)| v == o && rr == r))
        });
        if let Some(c) = free.or(swap) {
            let _ = g.squad_move(owner, u, SquadDest::Squad(s), Some(c));
        }
    }
}

#[derive(Default, Clone)]
struct TypeAgg {
    /// Fighter-battles committed, fell, withdrew, sat out.
    n: i64,
    fell: i64,
    withdrew: i64,
    sat: i64,
    /// Centi-HP: max HP, dealt, taken, healed.
    max_hp: i64,
    dealt: i64,
    taken: i64,
    healed: i64,
    actions: i64,
    swings: i64,
    misses: i64,
    crits: i64,
    kills: i64,
    /// Battles where it was in the formation, by the row it started in.
    rows: [i64; 3],
}

#[derive(Default)]
struct SideAgg {
    /// Fighter-battles of the side's own units in its squad, and of those: fell, withdrew; their
    /// HP and cost (centi-HP, hammers).
    committed: i64,
    fallen: i64,
    escaped: i64,
    max_hp: i64,
    taken: i64,
    cost: i64,
    cost_lost: i64,
    def_strike_dmg: i64,
}

#[derive(Default)]
struct Agg {
    runs: i64,
    waves: i64,
    /// Battles that pressed on (`press:N`): a later battle of the attacking squad's assault.
    pressed: i64,
    /// Turns of siege before the assault (`bombard:N` and the AI's bombards).
    siege_turns: i64,
    /// Per run, from the attacker's side: the defender's share of HP lost less its own (percent),
    /// and the hammers of HP it destroyed less those it lost; sums and sums of squares.
    net_hp: [f64; 2],
    net_cw: [f64; 2],
    results: [i64; 4],
    rounds: i64,
    sides: [SideAgg; 2],
    types: [BTreeMap<UnitType, TypeAgg>; 2],
    by_kind: [BTreeMap<String, i64>; 2],
    /// Per side, summed over the battles: the units of the battle in none of its squads (the
    /// side's other squads, the defenders' candidates not fielded, units a kill created that did
    /// not enter the field); the places a squad may fill (`ENGAGEMENT_SQUAD_PLACES`) and the lanes
    /// (constants since squads: 5 and 3 a battle); the places its squad filled (a large unit 2).
    reserve: [i64; 2],
    slots: [i64; 2],
    lanes: [i64; 2],
    used: [i64; 2],
    /// Per side, the runs it won.
    won: [i64; 2],
    /// Per side, its squads on its plot as staged.
    squads: [i64; 2],
}

fn fight(spec: &Spec, runs: i64, seed: u32) -> Agg {
    let d = ffh_data::global();
    let (g0, from, to, first) = stage(spec);
    let bytes = g0.save();
    let mut a = Agg::default();
    for (k, (p, at)) in [(PlayerId(0), from), (PlayerId(1), to)].into_iter().enumerate() {
        a.squads[k] = g0.squad_layouts_at(p, at).len() as i64;
    }
    let (tx, ty) = g0.map.xy(to);
    for k in 0..runs {
        let mut g = Game::load(d, &bytes).expect("a save of this build");
        g.soren_rand = Rng::new(
            seed.wrapping_add(k as u32)
                .wrapping_mul(2_654_435_761)
                .wrapping_add(17),
        );
        for _ in 0..spec.bombard {
            siege_turn(&mut g, from, true);
        }
        let mut siege_turns = spec.bombard as i64;
        let mut reports: Vec<BattleReport> = Vec::new();
        let (mut wave_orders, mut pressed) = (0usize, 0i64);
        let cap = spec.waves.max(spec.press);
        while reports.len() < cap {
            let pool = g.engage_attackers(PlayerId(0), from, to, WarTest::AtWar);
            // `press:N`: the squad that just fought presses on while the rule allows it (the
            // last report's `press_on`), named by the order.
            let press = spec.press > 0 && reports.last().is_some_and(|r| r.outcome.press_on);
            let press_lead = if press { pool.iter().copied().find(|&u| g.unit_assault_left(u, to) && g.units[u].squad.is_some()) } else { None };
            if press_lead.is_none() && wave_orders >= spec.waves {
                break;
            }
            // The order is given to the army's group (its bombard-first reads that group), else
            // to the group of the first unit that can still attack; the rules commit the
            // strongest squad of the units that can still attack (module comment, "Squads").
            let ready = pool.iter().copied().find(|&u| g.units[u].army.is_some()).or(pool.first().copied());
            let Some(lead) = press_lead.or(ready).or(if reports.is_empty() {
                Some(first)
            } else {
                None
            }) else {
                break;
            };
            let squad = press_lead.and_then(|u| g.units[u].squad);
            if press_lead.is_none() {
                wave_orders += 1;
            }
            let before = g.battle_report_next;
            let grp = g.units[lead].group.expect("a group");
            let made = match g.group_attack_force(grp, tx, ty, MOVE_DIRECT_ATTACK, squad) {
                Ok((made, _)) => made,
                Err(e) => {
                    eprintln!("{}: refused: {e}", spec.name);
                    break;
                }
            };
            let Some(r) = g.battle_reports.iter().find(|r| r.id >= before) else {
                // An AI stack with siege units bombards instead while a city guard lives
                // (`group_attack_force`'s bombard-first): another siege turn, up to 10 in all.
                if spec.bombard > 0 && siege_turns < 10 && made {
                    siege_turn(&mut g, from, false);
                    siege_turns += 1;
                    continue;
                }
                break;
            };
            let taken = r.outcome.result == ffh_core::engagement::EngageResult::Taken;
            reports.push(r.clone());
            pressed += press_lead.is_some() as i64;
            if taken {
                break;
            }
        }
        if reports.is_empty() {
            eprintln!("{}: no engagement", spec.name);
            continue;
        }
        a.waves += reports.len() as i64;
        a.pressed += pressed;
        a.siege_turns += siege_turns;
        a.runs += 1;
        let last = reports.last().unwrap();
        use ffh_core::engagement::EngageResult as R;
        a.results[match last.outcome.result {
            R::Taken => 0,
            R::Cleared => 1,
            R::Repulsed => 2,
            R::Held => 3,
        }] += 1;
        for r in &reports {
            add_report(&mut a, r, &spec.name);
        }
        let winner = match last.outcome.result {
            R::Taken | R::Cleared => 0,
            R::Repulsed | R::Held => 1,
        };
        a.won[winner] += 1;
        let (hp, cw) = run_net(&reports);
        a.net_hp[0] += hp;
        a.net_hp[1] += hp * hp;
        a.net_cw[0] += cw;
        a.net_cw[1] += cw * cw;
    }
    a
}

/// A turn of siege: the attackers on `from` that can bombard do (when `bombard`), then every
/// attacker's attacks and moves are reset for the next turn.
fn siege_turn(g: &mut Game, from: PlotIdx, bombard: bool) {
    let ours: Vec<UnitId> = g.map.plots[from].units.iter().copied().filter(|&u| g.units[u].owner == PlayerId(0)).collect();
    if bombard {
        for &u in &ours {
            if g.units.contains(u) && g.unit_can_bombard(u, from) {
                g.unit_bombard(u);
            }
        }
    }
    for &u in &ours {
        if g.units.contains(u) {
            g.units[u].made_attack = false;
            g.units[u].attacks_made = 0;
            g.units[u].moves = 0;
        }
    }
}

/// One run's net result from the attacker's side (`Agg::net_hp`, `Agg::net_cw`). A side's HP lost is
/// net of its healers' heals (the cost-weighted figure is not).
fn run_net(reports: &[BattleReport]) -> (f64, f64) {
    let d = ffh_data::global();
    let (mut taken, mut max_hp, mut cw) = ([0f64; 2], [0f64; 2], [0f64; 2]);
    for log in reports.iter().filter_map(|r| r.log.as_ref()) {
        for f in log.fighters.iter().filter(|f| f.place.is_some()) {
            let s = f.side.index();
            // Its side's net loss: what its units took before the battle (a siege's bombards; the
            // lab's units start whole) and in it, less what its healers healed them.
            let before = (100 * f.max_hp - f.hp_start).max(0);
            taken[s] += (before + f.taken - f.healed) as f64;
            max_hp[s] += 100.0 * f.max_hp as f64;
            if f.max_hp > 0 {
                cw[s] += f.taken as f64 / (100.0 * f.max_hp as f64) * d.units[f.unit_type].production_cost.max(0) as f64;
            }
        }
    }
    let frac = |s: usize| if max_hp[s] > 0.0 { 100.0 * taken[s] / max_hp[s] } else { 0.0 };
    (frac(1) - frac(0), cw[1] - cw[0])
}

/// Adds one engagement's battle log to the totals.
fn add_report(a: &mut Agg, r: &BattleReport, name: &str) {
    let d = ffh_data::global();
    let Some(log) = r.log.as_ref() else {
        eprintln!("{name}: no battle log");
        return;
    };
    for s in 0..2 {
        a.slots[s] += r.sides[s].slots as i64;
        a.lanes[s] += r.sides[s].lanes as i64;
        a.used[s] += r.sides[s].used as i64;
    }
    // The row a fighter fought in: an ambush's two swapped theirs.
    let row = |i: usize| {
        let from = log.events.iter().find_map(|e| match e {
            LogEvent::Ambush { units: [a, b], .. } if *a as usize == i => Some(*b as usize),
            LogEvent::Ambush { units: [a, b], .. } if *b as usize == i => Some(*a as usize),
            _ => None,
        });
        log.fighters[from.unwrap_or(i)].place.map(|p| p.1)
    };
    for (i, f) in log.fighters.iter().enumerate() {
        let s = f.side.index();
        if f.place.is_none() {
            a.reserve[s] += 1;
            continue;
        }
        // (A city guard is never trained: no cost.)
        let cost = d.units[f.unit_type].production_cost.max(0) as i64;
        let t = a.types[s].entry(f.unit_type).or_default();
        t.n += 1;
        t.max_hp += f.max_hp as i64;
        t.dealt += f.dealt as i64;
        t.taken += f.taken as i64;
        t.healed += f.healed as i64;
        if let Some(row) = row(i) {
            t.rows[(row as usize).min(2)] += 1;
        }
        let side = &mut a.sides[s];
        side.committed += 1;
        side.max_hp += f.max_hp as i64;
        side.taken += f.taken as i64;
        side.cost += cost;
        match f.fate {
            Some(LogFate::Fell { .. }) => {
                t.fell += 1;
                side.fallen += 1;
                side.cost_lost += cost;
            }
            Some(LogFate::Withdrew { .. }) => {
                t.withdrew += 1;
                side.escaped += 1;
            }
            Some(LogFate::SatOut) => t.sat += 1,
            _ => {}
        }
    }
    for e in &log.events {
        match e {
            LogEvent::Action(ev) => {
                let actor = &log.fighters[ev.actor as usize];
                let s = actor.side.index();
                let kind = format!("{:?}", ev.kind);
                let mut dmg = 0i64;
                let t = a.types[s].entry(actor.unit_type).or_default();
                t.actions += 1;
                for (j, h) in ev.hits.iter().enumerate() {
                    dmg += h.dmg as i64;
                    if j == 0 && !h.splash {
                        t.swings += 1;
                        if h.miss {
                            t.misses += 1;
                        }
                        if h.crit {
                            t.crits += 1;
                        }
                    }
                    if h.killed {
                        t.kills += 1;
                    }
                }
                *a.by_kind[s].entry(kind).or_default() += dmg;
                if let Some(h) = &ev.heal {
                    *a.by_kind[s].entry("Heal".into()).or_default() += h.amount as i64;
                }
            }
            LogEvent::DefStrike { striker, dmg, .. } => {
                let s = log.fighters[*striker as usize].side.index();
                a.sides[s].def_strike_dmg += *dmg as i64;
            }
            LogEvent::End { rounds, .. } => a.rounds += *rounds as i64,
            _ => {}
        }
    }
}

fn json(spec: &Spec, a: &Agg) -> String {
    let d = ffh_data::global();
    let mut s = String::new();
    let _ = write!(
        s,
        "{{\"name\":{:?},\"runs\":{},\"waves\":{},\"pressed\":{},\"results\":{:?},\"rounds\":{},\"siege_turns\":{},\"net_hp\":[{:.3},{:.3}],\"net_cw\":[{:.3},{:.3}]",
        spec.name, a.runs, a.waves, a.pressed, a.results, a.rounds, a.siege_turns, a.net_hp[0], a.net_hp[1], a.net_cw[0], a.net_cw[1]
    );
    let _ = write!(
        s,
        ",\"slots\":{:?},\"lanes\":{:?},\"used\":{:?},\"reserve\":{:?}",
        a.slots, a.lanes, a.used, a.reserve
    );
    let _ = write!(s, ",\"won\":{:?},\"squads\":{:?}", a.won, a.squads);
    s.push_str(",\"sides\":[");
    for k in 0..2 {
        let x = &a.sides[k];
        if k > 0 {
            s.push(',');
        }
        let _ = write!(
            s,
            "{{\"committed\":{},\"fallen\":{},\"escaped\":{},\"max_hp\":{},\"taken\":{},\"cost\":{},\"cost_lost\":{},\"def_strike_dmg\":{},\"by_kind\":{{",
            x.committed, x.fallen, x.escaped, x.max_hp, x.taken, x.cost, x.cost_lost, x.def_strike_dmg
        );
        for (i, (kind, v)) in a.by_kind[k].iter().enumerate() {
            let _ = write!(s, "{}{:?}:{}", if i > 0 { "," } else { "" }, kind, v);
        }
        s.push_str("},\"types\":{");
        for (i, (ty, t)) in a.types[k].iter().enumerate() {
            let _ = write!(
                s,
                "{}{:?}:{{\"n\":{},\"fell\":{},\"withdrew\":{},\"sat\":{},\"max_hp\":{},\"dealt\":{},\"taken\":{},\"healed\":{},\"actions\":{},\"swings\":{},\"misses\":{},\"crits\":{},\"kills\":{},\"rows\":{:?},\"cost\":{}}}",
                if i > 0 { "," } else { "" },
                d.type_name(*ty),
                t.n,
                t.fell,
                t.withdrew,
                t.sat,
                t.max_hp,
                t.dealt,
                t.taken,
                t.healed,
                t.actions,
                t.swings,
                t.misses,
                t.crits,
                t.kills,
                t.rows,
                d.units[*ty].production_cost.max(0)
            );
        }
        s.push_str("}}");
    }
    s.push_str("]}");
    s
}

pub fn cmd_battles(args: &[String]) {
    let usage = || -> ! {
        eprintln!("usage: ffh battles FILE [--runs N] [--seed S]");
        std::process::exit(2)
    };
    let mut file = None;
    let (mut runs, mut seed) = (200i64, 1u32);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--runs" => {
                runs = args
                    .get(i + 1)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| usage());
                i += 2;
            }
            "--seed" => {
                seed = args
                    .get(i + 1)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| usage());
                i += 2;
            }
            f if file.is_none() && !f.starts_with("--") => {
                file = Some(f.to_string());
                i += 1;
            }
            _ => usage(),
        }
    }
    let d = ffh_data::global();
    let text = std::fs::read_to_string(file.unwrap_or_else(|| usage())).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let mut specs = Vec::new();
    for (n, line) in text.lines().enumerate() {
        match parse_line(d, line) {
            Ok(Some(s)) => specs.push(s),
            Ok(None) => {}
            Err(e) => {
                eprintln!("line {}: {e}", n + 1);
                std::process::exit(2)
            }
        }
    }
    for s in &specs {
        let a = fight(s, runs, seed);
        println!("{}", json(s, &a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `press:N`: after the first order, the squad presses on while the rule allows (each run's
    /// battles are its first order and the ones that pressed on, at most N); without it one order.
    #[test]
    fn press_fights_the_assaults_later_battles() {
        let d = ffh_data::global();
        let spec = parse_line(d, "t | 3*CHAMPION,2*LONGBOWMAN | 3*AXEMAN,2*ARCHER | city fort:5 press:3").unwrap().unwrap();
        assert_eq!((spec.press, spec.waves), (3, 1));
        let a = fight(&spec, 3, 11);
        assert_eq!(a.runs, 3);
        assert!(a.waves >= a.runs && a.waves <= 3 * a.runs, "{} battles", a.waves);
        assert_eq!(a.pressed, a.waves - a.runs, "every battle after the first pressed on");
        let plain = parse_line(d, "t | 3*CHAMPION,2*LONGBOWMAN | 3*AXEMAN,2*ARCHER | city fort:5").unwrap().unwrap();
        let b = fight(&plain, 3, 11);
        assert_eq!((b.waves, b.pressed), (b.runs, 0));
    }

    /// A `city` or `walls` line stages a city without its guards; `guards` keeps its squad (of
    /// its wall type), and its DEFENDERS may be `-`.
    #[test]
    fn guards_keeps_the_citys_guard_squad() {
        let d = ffh_data::global();
        let city_of = |g: &Game, to: PlotIdx| g.map.plots[to].plot_city.expect("a city");
        let plain = parse_line(d, "t | 4*SKELETON | 2*WARRIOR | walls").unwrap().unwrap();
        assert!(!plain.guards);
        let (g, _, to, _) = stage(&plain);
        assert!(g.city_guard_units(city_of(&g, to)).is_empty());
        let spec = parse_line(d, "t | 4*SKELETON | - | walls guards").unwrap().unwrap();
        assert!(spec.city && spec.walls && spec.guards && spec.def.is_empty());
        let (g, _, to, _) = stage(&spec);
        let guards = g.city_guard_units(city_of(&g, to));
        assert_eq!(guards.len() as i32, d.defines.city_guards);
        assert!(guards.iter().all(|&u| g.units[u].unit_type == d.t::<UnitType>("UNIT_WALL_GUARD")));
        let a = fight(&spec, 3, 11);
        assert_eq!(a.runs, 3, "the guards are fought");
        let spec = parse_line(d, "t | 4*SKELETON | - | palisade guards").unwrap().unwrap();
        let (g, _, to, _) = stage(&spec);
        assert!(g.city_guard_units(city_of(&g, to)).iter().all(|&u| g.units[u].unit_type == d.t::<UnitType>("UNIT_PALISADE_GUARD")));
    }
}
