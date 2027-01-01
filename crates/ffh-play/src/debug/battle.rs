//! A battle between two squads of any units, fought by the rules on a small world of its own and
//! returned as the battle screens' log (`view::battles::battle_log`). The session, if any, is not
//! touched.
//!
//! As in `ffh battles` (the balance lab), a unit has only its type's own promotions: the
//! civilizations' races and the leaders' traits are taken off, so the battle is the two squads'.

use ffh_core::army::{SquadBody, SquadDest};
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::report::{BattleReport, CastEffect, LogEvent, LogFate};
use ffh_core::engagement::WarTest;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

use crate::json::{FieldError, Json};
use crate::names;
use crate::view::{battles, Viewer};

/// The defended tile: its key and name.
const GROUNDS: [(&str, &str); 4] = [("open", "Grassland"), ("forest", "Forest"), ("hills", "Hills"), ("city", "City")];

/// The two sides' civilizations (their banners and colours, red and blue).
const SIDES: [&str; 2] = ["CIVILIZATION_BANNOR", "CIVILIZATION_AMURITES"];

/// The battles the averages are of ([`DebugBattle::averages`]).
const RUNS: u32 = 200;

/// A battle to fight.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugBattle {
    pub attackers: Vec<UnitType>,
    pub defenders: Vec<UnitType>,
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

fn places(d: &GameData, u: UnitType) -> i32 {
    1 + d.units[u].large as i32
}

pub fn units_json(d: &GameData) -> Json {
    Json::Arr(
        d.units
            .keys()
            .filter(|&u| listed(d, u))
            .map(|u| crate::jobj! { "type" => names::name(d, u), "name" => names::display(d, u).into_owned(), "places" => places(d, u), "attacks" => attacks(d, u) })
            .collect(),
    )
}

pub fn grounds_json() -> Json {
    Json::Arr(GROUNDS.iter().map(|&(k, n)| crate::jobj! { "type" => k, "name" => n }).collect())
}

impl DebugBattle {
    /// `{attackers: [UNIT_X, ..], defenders: [..], ground?, seed?}`, checked.
    pub fn from_json(d: &GameData, j: &Json) -> Result<DebugBattle, FieldError> {
        let side = |key: &str| -> Result<Vec<UnitType>, FieldError> {
            let list: Vec<String> = j.req(key)?;
            let units = list.iter().map(|n| d.ty::<UnitType>(n).filter(|&u| listed(d, u)).ok_or_else(|| FieldError::new(key, format!("{n} is no unit that fights on land")))).collect::<Result<Vec<_>, _>>()?;
            let (used, most) = (units.iter().map(|&u| places(d, u)).sum::<i32>(), d.defines.engagement_squad_places);
            if used < 1 || used > most {
                return Err(FieldError::new(key, format!("1 to {most} places, got {used}")));
            }
            Ok(units)
        };
        let attackers = side("attackers")?;
        if let Some(&u) = attackers.iter().find(|&&u| !attacks(d, u)) {
            return Err(FieldError::new("attackers", format!("{} cannot attack", names::display(d, u))));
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
    /// of its own: `{runs, sides: [attackers, defenders]}`, a side `{damage, lost, units}`: the HP of
    /// damage it deals and its units that fall, each in hundredths, and its units.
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
        let side = |s: usize, units: usize| crate::jobj! { "damage" => (sum[s][0] + n / 2) / n, "lost" => (sum[s][1] * 100 + n / 2) / n, "units" => units };
        Ok(crate::jobj! { "runs" => runs, "sides" => crate::jarr![side(0, self.attackers.len()), side(1, self.defenders.len())] })
    }

    /// The two squads facing each other, before the battle: the attackers' group and the defended
    /// tile.
    fn stand_off(&self) -> Result<(Game, GroupId, PlotIdx), String> {
        let (mut g, from, to) = self.world()?;
        let (att, def) = (PlayerId(0), PlayerId(1));
        let mut first = None;
        for (p, at, types) in [(att, from, &self.attackers), (def, to, &self.defenders)] {
            let units = stand(&mut g, p, at, types);
            let squads = g.squad_layouts_at(p, at);
            if squads.len() != 1 || squads[0].units().len() != units.len() {
                return Err("The units do not fit in one squad.".into());
            }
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
        let (by, dmg) = match e {
            LogEvent::DefStrike { striker, dmg, .. } => (*striker, i64::from(*dmg)),
            LogEvent::Cast { caster, effect: CastEffect::Damage(hits), .. } => (*caster, hits.iter().map(|h| i64::from(h.1)).sum()),
            _ => continue,
        };
        t[log.fighters[by as usize].side.index()].0 += dmg;
    }
    Ok(t)
}

/// New units of `types` for `p` on `at`, standing in as few squads as hold them: the army units in
/// one army (in a city of `p`'s: its garrison), the others (heroes, summons, animals) put in its
/// squads by hand.
fn stand(g: &mut Game, p: PlayerId, at: PlotIdx, types: &[UnitType]) -> Vec<UnitId> {
    let d = g.d;
    let (x, y) = g.map.xy(at);
    let mut units = Vec::new();
    for &ty in types {
        let u = g.player_init_unit(p, ty, x, y, None, None);
        for k in d.promotions.keys() {
            if g.units[u].has_promotion[k] && !d.units[ty].free_promotions[k] {
                g.unit_set_has_promotion(u, k, false);
            }
        }
        units.push(u);
    }
    let army: Vec<UnitId> = units.iter().copied().filter(|&u| g.unit_is_army_unit(u)).collect();
    if g.map.plots[at].plot_city.is_none() && army.len() > 1 {
        let _ = g.army_form(p, &army);
    }
    g.player_army_sync(p);
    sort(g, p, at);
    // Each squad's units move to the first one while it has room.
    for &u in &units {
        let layouts = g.squad_layouts_at(p, at);
        let home = layouts.iter().find(|l| l.body != SquadBody::Loose).or(layouts.first());
        let Some(home) = home.filter(|l| l.cell_of(u).is_none()).and_then(|l| l.squad) else { continue };
        let _ = g.squad_move(p, u, SquadDest::Squad(home), None);
    }
    units
}

/// Auto-sorts every squad of `p` on `at`, each body apart.
fn sort(g: &mut Game, p: PlayerId, at: PlotIdx) {
    let ids: Vec<SquadId> = g.squad_layouts_at(p, at).iter().filter_map(|l| l.squad).collect();
    if !ids.is_empty() {
        let _ = g.squad_auto_sort(p, &ids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle(att: &[&str], def: &[&str], ground: &str) -> Result<Json, String> {
        let d = ffh_data::global();
        let j = crate::jobj! {
            "attackers" => att.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            "defenders" => def.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            "ground" => ground, "seed" => 3,
        };
        DebugBattle::from_json(d, &j).map_err(|e| format!("{e:?}"))?.fight()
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
        let names = |l: &[&str]| l.iter().map(|n| d.t::<UnitType>(n)).collect::<Vec<_>>();
        let n = |j: &Json, k: &str| j.get(k).and_then(Json::as_i64).unwrap();
        for (ground, _) in GROUNDS {
            for seed in 1..6 {
                let b = DebugBattle {
                    attackers: names(&["UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_ADEPT", "UNIT_DONAL"]),
                    defenders: names(&["UNIT_LONGBOWMAN", "UNIT_CHAMPION", "UNIT_WARRIOR"]),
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
    }
}
