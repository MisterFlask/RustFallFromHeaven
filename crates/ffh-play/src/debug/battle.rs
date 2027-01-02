//! A battle between two squads of any units, fought by the rules on a small world of its own and
//! returned as the battle screens' log (`view::battles::battle_log`). The session, if any, is not
//! touched.
//!
//! As in `ffh battles` (the balance lab), a unit has its type's own promotions: the civilizations'
//! races and the leaders' traits are taken off, so the battle is the two squads'. To those come the
//! level and the promotions chosen for it ([`DebugUnit`]), and it stands in the cell chosen for it.

use ffh_core::army::{Squad, SquadBody, SQUAD_CELLS, SQUAD_LANES};
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::report::{BattleReport, CastEffect, LogEvent, LogFate};
use ffh_core::engagement::WarTest;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::unit::training::promotion_pick_combats;
use ffh_data::*;

use crate::json::{FieldError, Json};
use crate::names;
use crate::view::{battles, unit_card, Viewer};

/// The defended tile: its key and name.
const GROUNDS: [(&str, &str); 4] = [("open", "Grassland"), ("forest", "Forest"), ("hills", "Hills"), ("city", "City")];

/// The two sides' civilizations (their banners and colours, red and blue).
const SIDES: [&str; 2] = ["CIVILIZATION_BANNOR", "CIVILIZATION_AMURITES"];

/// The battles the averages are of ([`DebugBattle::averages`]).
const RUNS: u32 = 200;

/// The highest level a unit can be given.
pub(super) const MAX_LEVEL: i32 = 30;

/// One unit of a side.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugUnit {
    pub ty: UnitType,
    pub level: i32,
    /// Its promotions beyond its type's own.
    pub promotions: Vec<PromotionType>,
    /// Where it stands in its squad: `row * 3 + lane`, row 0 the front (a large unit's first cell).
    pub cell: u8,
}

/// A battle to fight.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugBattle {
    pub attackers: Vec<DebugUnit>,
    pub defenders: Vec<DebugUnit>,
    /// One of [`GROUNDS`].
    pub ground: String,
    pub seed: u32,
}

/// Whether units of type `u` can stand in a battle here.
fn listed(d: &GameData, u: UnitType) -> bool {
    let ty = &d.units[u];
    !ty.base.graphical_only && !ty.suicide && d.type_engages_on_land(u) && ty.stats.is_some() && ty.fights()
}

/// Whether units of type `u` attack (the others only defend).
fn attacks(d: &GameData, u: UnitType) -> bool {
    let typed: i32 = d.units[u].damage_type_attack.iter().sum();
    !d.units[u].only_defensive && d.units[u].domain_type != Some(DomainType::DOMAIN_IMMOBILE) && d.units[u].moves > 0 && d.unit_stat(u, StatType::Attack) + typed > 0
}

/// The cells a unit of type `u` fills.
fn size(d: &GameData, u: UnitType) -> i32 {
    1 + d.units[u].large as i32
}

/// The places a new unit of type `u` takes in a squad: its cells and its bound summon's
/// (`Game::unit_squad_place_cost`).
fn places(d: &GameData, u: UnitType) -> i32 {
    let ty = &d.units[u];
    let known = d.battle_summons(u, |p| ty.free_promotions[p], ty.religion_type, None);
    let summon = known.into_iter().find(|&s| d.spells[s].py_requirement.is_empty()).and_then(|s| d.spells[s].create_unit_type);
    (size(d, u) + summon.map_or(0, |t| size(d, t))).min(d.defines.engagement_squad_places)
}

/// The units that can stand in a battle here: `{type, name, size, places, rows, attacks}` (`size` its
/// cells, `rows` the rows it prefers, the best first).
pub fn units_json(d: &GameData) -> Json {
    Json::Arr(
        d.units
            .keys()
            .filter(|&u| listed(d, u))
            .map(|u| crate::jobj! { "type" => names::name(d, u), "name" => names::display(d, u).into_owned(), "size" => size(d, u), "places" => places(d, u), "rows" => Json::Arr(d.engage_row_order(u).iter().map(|&r| Json::from(r)).collect()), "attacks" => attacks(d, u) })
            .collect(),
    )
}

pub fn grounds_json() -> Json {
    Json::Arr(GROUNDS.iter().map(|&(k, n)| crate::jobj! { "type" => k, "name" => n }).collect())
}

impl DebugUnit {
    /// `{type: UNIT_X, level?, promotions?: [PROMOTION_X, ..], cell?}`.
    fn from_json(d: &GameData, j: &Json) -> Result<DebugUnit, FieldError> {
        let name: String = j.req("type")?;
        let ty = d.ty::<UnitType>(&name).filter(|&u| listed(d, u)).ok_or_else(|| FieldError::new("type", format!("{name} is no unit that fights on land")))?;
        let level = j.get_or("level", 1)?;
        if !(1..=MAX_LEVEL).contains(&level) {
            return Err(FieldError::new("level", format!("1 to {MAX_LEVEL}, got {level}")));
        }
        let list: Vec<String> = j.get_or("promotions", Vec::new())?;
        let promotions = list.iter().map(|n| d.ty::<PromotionType>(n).ok_or_else(|| FieldError::new("promotions", format!("no promotion {n}")))).collect::<Result<_, _>>()?;
        let cell: i32 = j.get_or("cell", 1)?;
        if !(0..SQUAD_CELLS as i32).contains(&cell) || cell % i32::from(SQUAD_LANES) + size(d, ty) > i32::from(SQUAD_LANES) {
            return Err(FieldError::new("cell", format!("{} does not fit in cell {cell}", names::display(d, ty))));
        }
        Ok(DebugUnit { ty, level, promotions, cell: cell as u8 })
    }

    /// The unit for `p` at (x, y), with its level and promotions.
    fn make(&self, g: &mut Game, p: PlayerId, x: i32, y: i32) -> Result<UnitId, String> {
        let d = g.d;
        let u = g.player_init_unit(p, self.ty, x, y, None, None);
        for k in d.promotions.keys() {
            if g.units[u].has_promotion[k] && !d.units[self.ty].free_promotions[k] {
                g.unit_set_has_promotion(u, k, false);
            }
        }
        g.unit_set_level(u, self.level);
        let name = names::display(d, self.ty);
        let (first, second) = careers(g, u);
        let (mut trained, mut other) = (Vec::new(), Vec::new());
        for &k in &self.promotions {
            if d.units[self.ty].free_promotions[k] {
                continue;
            }
            if in_career(d, k) { &mut trained } else { &mut other }.push(k);
        }
        // The archetype or first sphere, then the specialty or second sphere.
        trained.sort_by_key(|k| !first.contains(k));
        for &k in &trained {
            let slot = if first.contains(&k) { &first } else { &second };
            if !slot.contains(&k) {
                return Err(format!("{name} cannot have {}.", names::display(d, k)));
            }
            if trained.iter().any(|&x| x != k && slot.contains(&x)) {
                return Err(format!("{name} can have only one promotion of the kind of {}.", names::display(d, k)));
            }
            if trained.iter().any(|&x| x != k && sphere(d, x).is_some() && sphere(d, x) == sphere(d, k)) {
                return Err(format!("{name} cannot have the same sphere twice."));
            }
            g.unit_train(u, k);
        }
        for k in other {
            g.unit_set_has_promotion(u, k, true);
        }
        if !g.units.contains(u) || g.unit_is_dead(u) || !g.unit_in_squads(u) {
            return Err(format!("{name} cannot fight with these promotions."));
        }
        Ok(u)
    }

    /// The unit alone, for the page's promotion editor: `{battle, base, places, held, primary,
    /// secondary, role, caster, others}`. `battle`: its battle sheet (`view::unit_card`); `base`:
    /// the sheet of a new unit of its type; `places`: what it takes in a squad; `held`: the
    /// promotions it has (one may give others, or keep another off); `primary` and `secondary`:
    /// what its two career slots can hold, `{p, sphere?}` (two of one sphere exclude each other);
    /// `role`: the one its type has in place of an archetype; `others`: every other promotion its
    /// type has not, `{p, fits}` ([`fits`]).
    pub fn describe(&self) -> Result<Json, String> {
        let battle = DebugBattle { attackers: Vec::new(), defenders: Vec::new(), ground: "open".into(), seed: 1 };
        let (mut g, at, _) = battle.world()?;
        let (d, p, (x, y)) = (g.d, PlayerId(0), g.map.xy(at));
        let fresh = DebugUnit { level: 1, promotions: Vec::new(), ..self.clone() };
        let sheet = |g: &Game, u: UnitId| {
            let mut j = Json::obj();
            unit_card::write(d, &unit_card::Sheet::of_unit(g, u, at), &mut j);
            j
        };
        let plain = fresh.make(&mut g, p, x, y)?;
        let base = sheet(&g, plain);
        let u = self.make(&mut g, p, x, y)?;
        let (first, second) = careers(&g, plain);
        let slot = |list: Vec<PromotionType>| {
            Json::Arr(
                list.into_iter()
                    .map(|k| {
                        let mut j = crate::jobj! { "p" => names::name(d, k) };
                        if let Some(s) = sphere(d, k) {
                            j.set("sphere", names::name(d, s));
                        }
                        j
                    })
                    .collect(),
            )
        };
        let others = d.promotions.keys().filter(|&k| !in_career(d, k) && !d.promotions[k].base.graphical_only && !d.units[self.ty].free_promotions[k]);
        Ok(crate::jobj! {
            "battle" => sheet(&g, u),
            "base" => base,
            "places" => g.unit_squad_place_cost(u),
            "held" => Json::Arr(d.promotions.keys().filter(|&k| g.units[u].has_promotion[k]).map(|k| Json::from(names::name(d, k))).collect()),
            "caster" => g.unit_is_training_caster(u),
            "role" => g.unit_type_role(self.ty).map_or(Json::Null, |k| Json::from(names::name(d, k))),
            "primary" => slot(first),
            "secondary" => slot(second),
            "others" => Json::Arr(others.map(|k| crate::jobj! { "p" => names::name(d, k), "fits" => fits(d, self.ty, k) }).collect()),
        })
    }
}

/// Reads one unit (`{unit: ..}` of the op `debug_unit`) and describes it ([`DebugUnit::describe`]).
pub fn unit_json(d: &GameData, j: &Json) -> Result<Result<Json, String>, FieldError> {
    Ok(DebugUnit::from_json(d, j)?.describe())
}

/// Whether promotion `k` is of the two career slots (a role is one a type starts with).
fn in_career(d: &GameData, k: PromotionType) -> bool {
    d.promotions[k].training.is_some_and(|t| !matches!(t, Training::Mutation(_)))
}

/// The sphere a career promotion teaches (its first rank).
fn sphere(d: &GameData, k: PromotionType) -> Option<PromotionType> {
    d.promotions[k].training.and_then(Training::sphere)
}

/// What the two career slots of `u` can hold, whatever the game would offer it: (archetypes or
/// first spheres, specialties or second spheres). The first is empty for a type with a role.
fn careers(g: &Game, u: UnitId) -> (Vec<PromotionType>, Vec<PromotionType>) {
    let d = g.d;
    let caster = g.unit_is_training_caster(u);
    if !g.unit_uses_training(u) || (caster && !g.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_CHANNELING1")]) {
        return (Vec::new(), Vec::new());
    }
    let can = |k: &PromotionType| g.training_fits_type(g.units[u].unit_type, *k);
    let of = |ok: fn(Training, bool) -> bool| d.training_promotions.iter().copied().filter(|&k| d.promotions[k].training.is_some_and(|t| ok(t, caster))).filter(can).collect();
    (
        of(|t, caster| if caster { matches!(t, Training::Sphere(..)) } else { matches!(t, Training::Primary(_)) }),
        of(|t, caster| if caster { matches!(t, Training::SecondSphere(..)) } else { matches!(t, Training::Specialty(_)) }),
    )
}

/// Whether a unit of type `ty` can come to have promotion `k` (one of no career slot) in a game: one
/// it picks at a level-up, a card's, equipment, or one given to units of its class (or to any). Not a
/// race its type has not, a mutation, a weapon above its type's, nor what nobody picks any more.
fn fits(d: &GameData, ty: UnitType, k: PromotionType) -> bool {
    let (info, unit) = (&d.promotions[k], &d.units[ty]);
    let class = unit.unit_combat_type;
    let weapon = ["PROMOTION_BRONZE_WEAPONS", "PROMOTION_IRON_WEAPONS", "PROMOTION_MITHRIL_WEAPONS"].iter().position(|n| d.ty::<PromotionType>(n) == Some(k));
    if info.race || info.training.is_some() || unit.no_promotions {
        return false;
    }
    if let Some(tier) = weapon {
        return unit.weapon_tier > tier as i32;
    }
    if info.equipment {
        return true;
    }
    if info.min_level != -1 {
        return class.is_some_and(|c| promotion_pick_combats(d, k).contains(&c));
    }
    d.unit_combats.keys().all(|c| !info.unit_combat[c]) || class.is_some_and(|c| info.unit_combat[c])
}

impl DebugBattle {
    /// `{attackers: [{type, level?, promotions?, cell}, ..], defenders: [..], ground?, seed?}`
    /// ([`DebugUnit`]), checked.
    pub fn from_json(d: &GameData, j: &Json) -> Result<DebugBattle, FieldError> {
        let side = |key: &str| -> Result<Vec<DebugUnit>, FieldError> {
            let list = j.get(key).and_then(Json::as_arr).ok_or_else(|| FieldError::missing(key))?;
            let units = list.iter().map(|u| DebugUnit::from_json(d, u)).collect::<Result<Vec<_>, _>>()?;
            let (used, most) = (units.iter().map(|u| size(d, u.ty)).sum::<i32>(), d.defines.engagement_squad_places);
            if used < 1 || used > most {
                return Err(FieldError::new(key, format!("1 to {most} places, got {used}")));
            }
            let mut taken = [false; SQUAD_CELLS];
            for u in &units {
                for c in u.cell..u.cell + size(d, u.ty) as u8 {
                    if std::mem::replace(&mut taken[c as usize], true) {
                        return Err(FieldError::new(key, format!("two units in cell {c}")));
                    }
                }
            }
            Ok(units)
        };
        let attackers = side("attackers")?;
        if let Some(u) = attackers.iter().find(|u| !attacks(d, u.ty)) {
            return Err(FieldError::new("attackers", format!("{} cannot attack", names::display(d, u.ty))));
        }
        let ground: String = j.get_or("ground", "open".to_string())?;
        if !GROUNDS.iter().any(|g| g.0 == ground) {
            return Err(FieldError::new("ground", format!("unknown ground {ground:?}")));
        }
        Ok(DebugBattle { attackers, defenders: side("defenders")?, ground, seed: j.get_or("seed", 1)? })
    }

    /// Fights it: the battle's log as the query `battle_log` answers it.
    pub fn fight(&self) -> Result<Json, String> {
        let (mut g, group, to) = self.stand_off()?;
        let id = clash(&mut g, group, to, self.seed)?.id;
        battles::battle_log(&Viewer::new(&g, PlayerId(0), false), id).map_err(|e| format!("the battle's log: {e:?}"))
    }

    /// The averages of [`RUNS`] battles, each fought as [`DebugBattle::fight`] fights it with a seed
    /// of its own: `{runs, sides: [attackers, defenders]}`, a side `{damage, lost, units, summons}`:
    /// the HP of damage it deals and its units that fall, each in hundredths, its units, and where
    /// its bound summons stand (`[{type, cell}]`).
    pub fn averages(&self) -> Result<Json, String> {
        self.averages_of(RUNS)
    }

    fn averages_of(&self, runs: u32) -> Result<Json, String> {
        let (mut ready, group, to) = self.stand_off()?;
        // The log is kept for the defenders' sake: a human attacker's would hold a forecast, which
        // takes far longer than the battle.
        ready.players[PlayerId(0)].human = false;
        ready.players[PlayerId(1)].human = true;
        let mut sum = [[0i64; 2]; 2];
        for i in 0..runs {
            let mut g = ready.scratch_copy();
            let t = tally(clash(&mut g, group, to, self.seed.wrapping_add(i))?)?;
            for s in 0..2 {
                sum[s][0] += t[s].0;
                sum[s][1] += t[s].1;
            }
        }
        let n = i64::from(runs.max(1));
        let plots = [ready.groups[group].units.first().and_then(|&u| ready.unit_plot_opt(u)), Some(to)];
        let side = |s: usize, units: usize| {
            let p = PlayerId(s as u8);
            let summons = plots[s].map_or(Vec::new(), |at| ready.squad_layouts_at(p, at)).iter().flat_map(|l| ready.squad_summon_cells(l)).collect::<Vec<_>>();
            let summons = summons.iter().map(|c| crate::jobj! { "type" => names::name(ready.d, c.unit_type), "cell" => i32::from(c.cell) }).collect();
            crate::jobj! { "damage" => (sum[s][0] + n / 2) / n, "lost" => (sum[s][1] * 100 + n / 2) / n, "units" => units, "summons" => Json::Arr(summons) }
        };
        Ok(crate::jobj! { "runs" => runs, "sides" => crate::jarr![side(0, self.attackers.len()), side(1, self.defenders.len())] })
    }

    /// The two squads facing each other, before the battle: the attackers' group and the defended
    /// tile.
    fn stand_off(&self) -> Result<(Game, GroupId, PlotIdx), String> {
        let (mut g, from, to) = self.world()?;
        let (att, def) = (PlayerId(0), PlayerId(1));
        let mut first = None;
        for (p, at, side, of) in [(att, from, "attackers", &self.attackers), (def, to, "defenders", &self.defenders)] {
            let units = stand(&mut g, p, at, of)?;
            let (used, most) = (units.iter().map(|&u| g.unit_squad_place_cost(u)).sum::<i32>(), g.player_squad_places(p));
            if used > most {
                return Err(format!("The {side} take {used} places (bound summons included); a squad has {most}."));
            }
            array(&mut g, p, at, &units, of)?;
            first = first.or(units.first().copied());
        }
        // Invisible defenders are seen, or nobody could attack them.
        for u in g.map.plots[to].units.clone() {
            g.units[u].invisible_type = None;
        }
        if let Some(u) = first {
            g.unit_change_see_invisible(u, 1);
        }
        let able = g.engage_attackers(att, from, to, WarTest::AtWar);
        if let Some(&u) = g.map.plots[from].units.iter().find(|u| !able.contains(u)) {
            return Err(format!("{} cannot attack there.", names::display(g.d, g.units[u].unit_type)));
        }
        let group = first.and_then(|u| g.units[u].group).ok_or("The attackers have no group.")?;
        // (A human's group attacks only what it saw as its move began.)
        g.groups[group].last_plot_visible = true;
        Ok((g, group, to))
    }

    /// A duel map with the two players at war, and two tiles side by side: the attackers' and the
    /// defended one.
    fn world(&self) -> Result<(Game, PlotIdx, PlotIdx), String> {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
        for (slot, civ) in setup.players.iter_mut().zip(SIDES) {
            let civ = d.t::<CivilizationType>(civ);
            slot.civ = Some(civ);
            slot.leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
        }
        let mut g = Game::new(d, setup);
        g.game_init();
        let clear = |g: &Game, p: PlotIdx| {
            let plot = &g.map.plots[p];
            !g.plot_is_water(p) && !g.plot_is_peak(p) && !g.plot_is_hills(p) && plot.units.is_empty() && plot.owner.is_none() && plot.improvement_type.is_none() && plot.bonus_type.is_none()
        };
        let pair = g.map.plot_ids().filter(|&p| clear(&g, p)).find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            (clear(&g, q) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST))).then_some((p, q))
        });
        let (from, to) = pair.ok_or("No two free tiles side by side.")?;
        for p in [from, to] {
            g.plot_set_terrain_type(p, d.t("TERRAIN_GRASS"), false);
            g.plot_set_feature_type(p, None);
        }
        match self.ground.as_str() {
            "forest" => g.plot_set_feature_type(to, Some(d.t("FEATURE_FOREST"))),
            "hills" => g.plot_set_plot_type(to, PlotType::PLOT_HILLS, false),
            _ => {}
        }
        let (a, b) = (PlayerId(0), PlayerId(1));
        let (ta, tb) = (g.players[a].team, g.players[b].team);
        // The techs a squad of the full size needs.
        for tech in d.techs.keys().filter(|&t| d.techs[t].squad_places_change > 0) {
            for t in [ta, tb] {
                g.team_set_has_tech(t, tech, true, None, false, false);
            }
        }
        g.team_meet(ta, tb, false);
        g.team_declare_war(ta, tb, false, None);
        // A battle's log is kept when a human fights in it.
        g.players[a].human = true;
        if self.ground == "city" {
            let (x, y) = g.map.xy(to);
            let c = g.player_init_city(b, x, y, true, true);
            g.city_set_population(c, 6);
            // (Its guards would fight as a squad of their own.)
            g.city_remove_guards(c);
        }
        Ok((g, from, to))
    }
}

/// `group` attacks `to` with the dice of `seed`: the battle's report.
fn clash(g: &mut Game, group: GroupId, to: PlotIdx, seed: u32) -> Result<&BattleReport, String> {
    g.soren_rand.reseed(seed);
    let (x, y) = g.map.xy(to);
    g.group_attack_force(group, x, y, MOVE_DIRECT_ATTACK, None)?;
    g.battle_reports_of(PlayerId(0)).max_by_key(|r| r.id).ok_or_else(|| "No battle was fought.".into())
}

/// Each side's damage dealt (centi-HP: the strikes and spells before the battle too, and what the units it
/// called in dealt) and its units that fell (not those called in).
fn tally(r: &BattleReport) -> Result<[(i64, i64); 2], String> {
    let log = r.log.as_deref().ok_or("The battle has no log.")?;
    let mut t = [(0, 0); 2];
    for f in &log.fighters {
        let s = &mut t[f.side.index()];
        s.0 += i64::from(f.dealt);
        s.1 += i64::from(f.summoner.is_none() && matches!(f.fate, Some(LogFate::Fell { .. })));
    }
    for e in &log.events {
        if let LogEvent::Cast { caster, effect: CastEffect::Damage(hits), .. } = e {
            t[log.fighters[*caster as usize].side.index()].0 += hits.iter().map(|h| i64::from(h.1)).sum::<i64>();
        }
    }
    Ok(t)
}

/// Puts `units` in one squad, set by hand, in the cells of `of`.
fn array(g: &mut Game, p: PlayerId, at: PlotIdx, units: &[UnitId], of: &[DebugUnit]) -> Result<(), String> {
    // A hero's squad takes any unit; another is its army's or garrison's, and takes loose units too.
    let hero = units.iter().any(|&u| g.unit_is_hero(u));
    let body = units.iter().map(|&u| g.unit_squad_body(u)).find(|&b| !hero && b != SquadBody::Loose).unwrap_or(SquadBody::Loose);
    let squad = g.squads.insert_with(|id| Squad { id, owner: p, body, hand_set: true, fought_turn: -1, fought: 0, dealt: false });
    for (&u, x) in units.iter().zip(of) {
        g.units[u].squad = Some(squad);
        g.units[u].squad_cell = x.cell;
    }
    g.player_squad_sync(p);
    let placed = match g.squad_layouts_at(p, at).as_slice() {
        [l] => l.hand_set && l.units().len() == units.len() && units.iter().zip(of).all(|(&u, x)| l.cell_of(u) == Some(x.cell)),
        _ => false,
    };
    if placed { Ok(()) } else { Err("The units cannot stand together in those cells.".into()) }
}

/// New units for `p` on `at`, the army units among them in one army (in a city of `p`'s: its garrison).
fn stand(g: &mut Game, p: PlayerId, at: PlotIdx, of: &[DebugUnit]) -> Result<Vec<UnitId>, String> {
    let (x, y) = g.map.xy(at);
    let units = of.iter().map(|u| u.make(g, p, x, y)).collect::<Result<Vec<_>, _>>()?;
    let army: Vec<UnitId> = units.iter().copied().filter(|&u| g.unit_is_army_unit(u)).collect();
    if g.map.plots[at].plot_city.is_none() && army.len() > 1 {
        let _ = g.army_form(p, &army);
    }
    g.player_army_sync(p);
    Ok(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(name: &str, cell: i32) -> Json {
        crate::jobj! { "type" => name, "cell" => cell }
    }

    /// A side of plain units, each in the first free cells from the front.
    fn side(names: &[&str]) -> Json {
        let d = ffh_data::global();
        let mut at = 0;
        let units = names.iter().map(|n| {
            let size = d.ty::<UnitType>(n).map_or(1, |u| size(d, u));
            if at % 3 + size > 3 {
                at += 3 - at % 3;
            }
            at += size;
            unit(n, at - size)
        });
        Json::Arr(units.collect())
    }

    fn of(att: Json, def: Json, ground: &str) -> Result<DebugBattle, String> {
        let j = crate::jobj! { "attackers" => att, "defenders" => def, "ground" => ground, "seed" => 3 };
        DebugBattle::from_json(ffh_data::global(), &j).map_err(|e| format!("{e:?}"))
    }

    fn battle(att: &[&str], def: &[&str], ground: &str) -> Result<Json, String> {
        of(side(att), side(def), ground)?.fight()
    }

    /// Each unit fights from the cell it was put in, on both sides and every ground, in the battle
    /// watched and in those of the averages (where the defenders' log is the one kept).
    #[test]
    fn units_fight_from_the_cells_chosen() {
        let d = ffh_data::global();
        let hero = "UNIT_DONAL";
        let large = d.units.keys().find(|&u| listed(d, u) && attacks(d, u) && size(d, u) == 2 && places(d, u) == 2).map(|u| names::name(d, u)).unwrap();
        // Deliberately not what the rules would choose: archers in front, a large unit at the rear.
        let att = [("UNIT_ARCHER", 0), ("UNIT_AXEMAN", 8), (hero, 5), (large, 6)];
        let def = [(large, 1), ("UNIT_WARRIOR", 6), ("UNIT_ARCHER", 0), (hero, 8)];
        let of_side = |l: &[(&str, i32)]| Json::Arr(l.iter().map(|&(n, c)| unit(n, c)).collect());
        for (ground, _) in GROUNDS {
            let b = of(of_side(&att), of_side(&def), ground).unwrap();
            let (ready, group, to) = b.stand_off().unwrap();
            for defenders_log in [false, true] {
                let mut g = ready.scratch_copy();
                g.players[PlayerId(0)].human = !defenders_log;
                g.players[PlayerId(1)].human = defenders_log;
                let r = clash(&mut g, group, to, 3).unwrap();
                let log = r.log.as_deref().unwrap();
                for (s, want) in [&att, &def].into_iter().enumerate() {
                    let mut got: Vec<(String, i32)> = log.fighters.iter().filter(|f| f.side.index() == s && f.summoner.is_none()).map(|f| (names::name(d, f.unit_type).to_string(), f.place.map_or(-1, |(lane, row)| i32::from(row) * 3 + i32::from(lane)))).collect();
                    let mut want: Vec<(String, i32)> = want.iter().map(|&(n, c)| (n.to_string(), c)).collect();
                    got.sort();
                    want.sort();
                    assert_eq!(got, want, "{ground}, side {s}, the defenders' log: {defenders_log}");
                }
            }
        }
    }

    fn trained(name: &str, level: i32, promotions: &[&str]) -> Json {
        unit(name, 1).with("level", level).with("promotions", promotions.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    fn describe(j: &Json) -> Result<Json, String> {
        unit_json(ffh_data::global(), j).map_err(|e| format!("{e:?}"))?
    }

    fn num(j: &Json, part: &str, key: &str) -> i64 {
        j.get(part).and_then(|b| b.get(key)).and_then(Json::as_i64).unwrap()
    }

    fn has(j: &Json, key: &str, name: &str) -> bool {
        j.get(key).and_then(Json::as_arr).unwrap().iter().any(|x| x.as_str() == Some(name) || x.get("p").and_then(Json::as_str) == Some(name))
    }

    #[test]
    fn a_unit_has_its_level_and_promotions() {
        let plain = describe(&trained("UNIT_AXEMAN", 1, &[])).unwrap();
        assert_eq!(plain.get("battle"), plain.get("base"));
        assert!(has(&plain, "primary", "PROMOTION_ARCHETYPE_DUELIST") && has(&plain, "secondary", "PROMOTION_SPECIALTY_HORSE"));
        // A level counts through its archetype.
        let duelist = |level| num(&describe(&trained("UNIT_AXEMAN", level, &["PROMOTION_ARCHETYPE_DUELIST"])).unwrap(), "battle", "engage_attack");
        assert!(duelist(5) > duelist(2) && duelist(2) > duelist(1));
        // It fights with them.
        let b = of(Json::Arr(vec![trained("UNIT_AXEMAN", 9, &["PROMOTION_ARCHETYPE_DUELIST", "PROMOTION_MITHRIL_WEAPONS"])]), side(&["UNIT_WARRIOR"]), "open").unwrap();
        let log = b.fight().unwrap();
        assert_eq!(log.get("fighters").and_then(Json::as_arr).unwrap()[0].get("level").and_then(Json::as_i64), Some(9));
        // A mage learns its spheres' ranks, and no sphere twice.
        let mage = describe(&trained("UNIT_MAGE", 4, &["PROMOTION_SECONDARY_ICE", "PROMOTION_PRIMARY_FIRE"])).unwrap();
        assert!(has(&mage, "held", "PROMOTION_FIRE2") && has(&mage, "held", "PROMOTION_ICE2"), "{mage}");
        assert!(describe(&trained("UNIT_MAGE", 4, &["PROMOTION_PRIMARY_FIRE", "PROMOTION_SECONDARY_FIRE"])).unwrap_err().contains("same sphere"));
        for bad in [vec!["PROMOTION_ARCHETYPE_DUELIST", "PROMOTION_ARCHETYPE_MAULER"], vec!["PROMOTION_PRIMARY_FIRE"]] {
            assert!(describe(&trained("UNIT_AXEMAN", 2, &bad)).is_err(), "{bad:?}");
        }
        assert!(describe(&trained("UNIT_AXEMAN", 0, &[])).is_err());
    }

    /// Every promotion the editor offers, alone on a fighter and on a caster: a battle or a reason.
    #[test]
    fn any_promotion_can_be_tried() {
        let d = ffh_data::global();
        let all: Vec<&str> = d.promotions.keys().map(|k| names::name(d, k)).collect();
        let sweep = |list: &[&str]| {
            let mut refused = 0;
            for p in list {
                for ty in ["UNIT_AXEMAN", "UNIT_MAGE"] {
                    let one = || Json::Arr(vec![trained(ty, 3, &[p])]);
                    for (a, b) in [(one(), side(&["UNIT_WARRIOR"])), (side(&["UNIT_WARRIOR"]), one())] {
                        refused += of(a, b, "open").unwrap().fight().is_err() as usize;
                    }
                }
            }
            refused
        };
        let refused: usize = std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|part| s.spawn(move || sweep(part))).collect();
            parts.into_iter().map(|t| t.join().unwrap()).sum()
        });
        // (The refused: the careers of other kinds of units, and what keeps a unit from fighting.)
        assert!(refused < all.len() * 2, "{refused} of {} battles refused", all.len() * 4);
    }

    fn fighters(log: &Json) -> usize {
        log.get("fighters").and_then(Json::as_arr).unwrap().len()
    }

    #[test]
    fn squads_of_any_units_fight_on_every_ground() {
        for (ground, _) in GROUNDS {
            // A hero and casters beside army units; the same seed is the same battle.
            let att = ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_ADEPT", "UNIT_DONAL"];
            let def = ["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_CHAMPION"];
            let log = battle(&att, &def, ground).unwrap();
            assert!(fighters(&log) >= 8, "{ground}: {log}");
            assert_eq!(log, battle(&att, &def, ground).unwrap());
        }
    }

    /// The averages are of the battles that are watched: one battle's are its log's own numbers.
    #[test]
    fn the_averages_are_of_the_battles_watched() {
        let d = ffh_data::global();
        let units = |l: &[&str]| side(l).as_arr().unwrap().iter().map(|u| DebugUnit::from_json(d, u).unwrap()).collect::<Vec<_>>();
        let n = |j: &Json, k: &str| j.get(k).and_then(Json::as_i64).unwrap();
        for (ground, _) in GROUNDS {
            for seed in 1..6 {
                let b = DebugBattle {
                    attackers: units(&["UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_ADEPT", "UNIT_DONAL"]),
                    defenders: units(&["UNIT_LONGBOWMAN", "UNIT_CHAMPION", "UNIT_WARRIOR"]),
                    ground: ground.into(),
                    seed,
                };
                let log = b.fight().unwrap();
                let avg = b.averages_of(1).unwrap();
                let fighters = log.get("fighters").and_then(Json::as_arr).unwrap();
                // (The opening is round 0: a fighter's `dealt` is of the rounds after it.)
                let opening = |s: i64| -> i64 {
                    let by = |e: &&Json| n(e, "round") == 0 && e.get("actor").and_then(Json::as_i64).is_some_and(|a| n(&fighters[a as usize], "side") == s);
                    let hits = |e: &Json| e.get("hits").and_then(Json::as_arr).map_or(0, |h| h.iter().map(|h| n(h, "dmg")).sum::<i64>());
                    log.get("events").and_then(Json::as_arr).unwrap().iter().filter(by).map(hits).sum()
                };
                for (s, side) in avg.get("sides").and_then(Json::as_arr).unwrap().iter().enumerate() {
                    let mine = || fighters.iter().filter(|f| n(f, "side") == s as i64);
                    let dealt: i64 = mine().map(|f| n(f, "dealt")).sum();
                    assert_eq!(n(side, "damage"), dealt + opening(s as i64), "{ground} seed {seed} side {s}: {avg}");
                    let fell = mine().filter(|f| f.get("summoner").is_none_or(|x| *x == Json::Null) && f.get("fate").and_then(|x| x.get("kind")).and_then(Json::as_str) == Some("Fell")).count();
                    assert_eq!(n(side, "lost"), 100 * fell as i64, "{ground} seed {seed} side {s}: {avg}");
                }
            }
        }
    }

    /// Every unit the menu lists fights: alone against a Warrior, on the side it can take.
    #[test]
    fn every_listed_unit_fights() {
        let d = ffh_data::global();
        let list = units_json(d);
        let all = list.as_arr().unwrap();
        // (A world is made for each battle: four at a time.)
        let sweep = &|units: &[Json]| {
            let mut bad = Vec::new();
            for u in units {
                let name = u.get("type").and_then(Json::as_str).unwrap();
                if u.get("attacks") == Some(&Json::Bool(true)) {
                    if let Err(e) = battle(&[name], &["UNIT_WARRIOR"], "open") {
                        bad.push(format!("{name} attacking: {e}"));
                    }
                }
                if let Err(e) = battle(&["UNIT_WARRIOR"], &[name], "open") {
                    bad.push(format!("{name} defending: {e}"));
                }
                // The places it is listed with are those it takes.
                let (told, takes) = (u.get("places").and_then(Json::as_i64), describe(&unit(name, 0)).unwrap().get("places").and_then(Json::as_i64));
                if told != takes {
                    bad.push(format!("{name}: listed with {told:?} places, takes {takes:?}"));
                }
            }
            bad
        };
        let bad: Vec<String> = std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|part| s.spawn(move || sweep(part))).collect();
            parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), all.len(), bad.join("\n"));
    }

    #[test]
    fn a_side_holds_one_squad() {
        let six = ["UNIT_WARRIOR"; 6];
        assert!(battle(&six, &["UNIT_WARRIOR"], "open").unwrap_err().contains("1 to 5 places, got 6"));
        assert!(battle(&[], &["UNIT_WARRIOR"], "open").unwrap_err().contains("got 0"));
        assert!(battle(&["UNIT_CARAVEL"], &["UNIT_WARRIOR"], "open").unwrap_err().contains("no unit that fights on land"));
        let two = |a, b| of(Json::Arr(vec![unit("UNIT_WARRIOR", a), unit("UNIT_WARRIOR", b)]), side(&["UNIT_WARRIOR"]), "open");
        assert!(two(4, 4).unwrap_err().contains("two units in cell 4"));
        assert!(two(4, 9).unwrap_err().contains("does not fit in cell 9"));
    }
}
