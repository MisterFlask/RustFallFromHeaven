//! Staged situations for testing the clients (`ffh-play stage
//! capture|attack|automoves|load|trade|breakaway|diplomacy|automate|workers|armies|governors|governors-mixed|engagement|election|corrupt|crusade|cards|sea|outpost|rituals|rituals-pending|tithe|ritual-civ:CIVILIZATION_X|ritual-due:CIVILIZATION_X|ritual-notech:CIVILIZATION_X|ice|trade-ready|trade-routes|trade-closed|trade-raid|capture-vassal|capture-vassal-give|capture-vassal-noleader|capture-vassal-carcosa|capital-target|capital-held|capital-due|raid-war|raid-war-on|raid-war-over|raid-war-raided|raid-war-quiet|casus-belli-raided|casus-belli-raider|casus-belli-war|casus-belli-defending|casus-belli-lent|muster|muster-civic DIR`,
//! and the transports' tests): a saved game at a human control point arranged with rules calls,
//! so that a client can be tried on a situation a fresh game reaches only by chance (a captured
//! city's keep/raze decision, an attack, the AutoMoves rule between commands, the transport
//! picker, a trade with a civilization met, a leader's first contact and war declaration). Each writes only `DIR/KIND.ffhsave` and its sidecar: the staged game is played with
//! no journal and no autosaves, so a `DIR` that is also a game's directory keeps its journal and
//! autosaves (P5 review). Nothing here is used in play.

use std::path::{Path, PathBuf};
use std::sync::Arc;

mod capture;
mod casus_belli;
mod council;
mod muster;
mod planar_gate;
mod take_over;
mod raid_war;
mod rituals;
mod trade;
pub use capture::capture_vassal;
pub use casus_belli::casus_belli;
pub use council::council;
pub use muster::muster;
pub use planar_gate::planar_gate;
pub use take_over::{offer_contract, offer_seal, prophecy};
pub use raid_war::raid_war;
pub use trade::trade as trade_scene;
pub use rituals::{ritual_civ, ritual_due, ritual_notarget, ritual_notech, rituals, rituals_pending, rituals_hurry, tithe, StagedRitualCiv, StagedRituals, StagedTithe};

use ffh_core::ids::{PlayerId, PlotIdx, UnitId, VoteId};
use ffh_core::path::{FinderKind, PathFinder};
use ffh_core::structs::MissionData;
use ffh_data::*;

use crate::command::{CmdOk, Command};
use crate::human::AdvisorAnswerer;
use crate::json::Json;
use crate::session::{Session, SessionOptions, Stop};
use crate::setup::NewGame;

/// A saved game at a human control point (turn 4 of a duel, seed 11) where the human's warrior
/// `unit` stands next to an undefended size-3 AI city at (`x`, `y`) of a team at war with it: a
/// `move` onto the city captures it and raises the keep/raze decision inside the command.
pub struct StagedCapture {
    /// `<dir>/capture.ffhsave` (with its sidecar).
    pub save: PathBuf,
    pub unit: UnitId,
    pub x: i32,
    pub y: i32,
    /// Game turn of the save.
    pub turn: i32,
}

/// A saved game at a human control point (turn 3 of a duel, seed 20) where one group (`ready`,
/// a new warrior alone on a free plot near the capital) is ready and another (`mover`, a land unit) has a MOVE_TO order
/// two or more turns long queued with its moves left (an "auto unit"); every other group sleeps
/// and no barbarian or animal is left (a human group in danger drops its orders). Skipping
/// `ready` leaves nothing ready while `mover` has orders: the exe's next frame sends AutoMoves
/// (`updateTestEndTurn`), which moves `mover` before the end of the turn.
pub struct StagedAutoMoves {
    pub save: PathBuf,
    pub ready: UnitId,
    pub mover: UnitId,
    /// Where `mover` stands in the save.
    pub from: (i32, i32),
    pub turn: i32,
}

impl StagedCapture {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "capture", "save" => self.save.display().to_string(), "unit" => self.unit, "x" => self.x, "y" => self.y, "turn" => self.turn }
    }
}

impl StagedAutoMoves {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "automoves", "save" => self.save.display().to_string(), "ready" => self.ready, "mover" => self.mover,
            "from" => crate::jarr![self.from.0, self.from.1], "turn" => self.turn,
        }
    }
}

/// A duel with the human's settler settled, played (forced end turns) to `turn`.
fn duel_at(dir: &Path, seed: u32, turn: i32) -> Result<Session, String> {
    duel_as(dir, seed, turn, None)
}

/// [`duel_at`] with the human's civilization (`None`: random).
fn duel_as(dir: &Path, seed: u32, turn: i32, civ: Option<&str>) -> Result<Session, String> {
    duel_with(dir, seed, turn, civ, &[])
}

/// [`duel_as`] with game options on.
fn duel_with(dir: &Path, seed: u32, turn: i32, civ: Option<&str>, options: &[GameOptionType]) -> Result<Session, String> {
    game_with(dir, seed, turn, 1, "WORLDSIZE_DUEL", civ, options)
}

/// [`duel_with`] with `opponents` AI civilizations on a world of size `world` (a type name).
fn game_with(dir: &Path, seed: u32, turn: i32, opponents: usize, world: &str, civ: Option<&str>, options: &[GameOptionType]) -> Result<Session, String> {
    played_game(Some(dir.to_path_buf()), seed, turn, opponents, world, civ, options)
}

/// [`game_with`], its saves in `dir` (`None`: it cannot be saved by name).
pub(crate) fn played_game(dir: Option<PathBuf>, seed: u32, turn: i32, opponents: usize, world: &str, civ: Option<&str>, options: &[GameOptionType]) -> Result<Session, String> {
    let d = ffh_data::global();
    let mut ng = NewGame::new(d, seed);
    ng.opponents = opponents;
    ng.world = d.t(world);
    ng.civ = civ.map(|c| d.t::<CivilizationType>(c));
    ng.options.extend_from_slice(options);
    // Only the staged save goes to `dir`: no journal, no autosave ring (which would overwrite and
    // prune the autosaves of a game kept there).
    let opts = SessionOptions { saves_dir: dir, autosave_keep: 0, journal: false, ..Default::default() };
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), opts).map_err(|e| format!("new game: {e:?}"))?;
    let advance = |s: &mut Session| match s.advance(&mut |_| {}) {
        Stop::Human => Ok(()),
        other => Err(format!("the game stopped: {other:?}")),
    };
    advance(&mut s)?;
    let h = s.human;
    let ok = |s: &mut Session, c: Command| match s.execute(&c) {
        Ok(CmdOk::Applied { .. }) => Ok(()),
        other => Err(format!("{c:?} -> {other:?}")),
    };
    let settler = s.g.players[h].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found).ok_or("no settler")?;
    ok(&mut s, Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false })?;
    while s.g.game_turn() < turn {
        choose_perks(&mut s);
        ok(&mut s, Command::EndTurn { force: true, declare_war: false })?;
        advance(&mut s)?;
    }
    choose_perks(&mut s);
    Ok(s)
}

/// Chooses the first perk of each of the human's cities that was offered one: the choice blocks the
/// end of the turn (an Organized leader's cities have it from culture level 2, about turn 5).
fn choose_perks(s: &mut Session) {
    for c in s.g.players[s.human].cities.clone() {
        s.g.city_choose_specialty(c, 0);
    }
}

/// Writes a [`StagedCapture`] into `dir` (a game directory).
pub fn capture(dir: &Path) -> Result<StagedCapture, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let (c, owner) = s.g.cities.iter().find(|(_, c)| c.owner != h && !s.g.player_is_barbarian(c.owner)).map(|(id, c)| (id, c.owner)).ok_or("no AI city")?;
    let g = &mut s.g;
    g.city_set_population(c, 3);
    let city_plot = g.city_plot(c);
    for u in g.map.plots[city_plot].units.clone() {
        g.unit_kill(u, false, None);
    }
    let (my, their) = (g.players[h].team, g.players[owner].team);
    g.team_meet(my, their, false);
    g.team_declare_war(my, their, false, None);
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let mut attacker = None;
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
        let Some(p) = g.plot_xy(cx, cy, dx, dy) else { continue };
        if g.plot_is_water(p) || g.plot_is_impassable(p) || !g.map.plots[p].units.is_empty() {
            continue;
        }
        let (px, py) = (g.map.plots[p].x, g.map.plots[p].y);
        let u = g.player_init_unit(h, warrior, px, py, None, None);
        if g.unit_can_move_or_attack_into(u, city_plot, false) {
            attacker = Some(u);
            break;
        }
        g.unit_kill(u, false, None);
    }
    let unit = attacker.ok_or("no plot to attack from")?;
    let paths = s.save("capture").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedCapture { save: paths.save, unit, x: cx, y: cy, turn: s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) where the human's warrior
/// `unit` stands next to a barbarian warrior at (`x`, `y`) in the open: hovering it shows the
/// attack odds, a `move` there attacks it.
pub struct StagedAttack {
    pub save: PathBuf,
    pub unit: UnitId,
    pub enemy: UnitId,
    pub x: i32,
    pub y: i32,
    pub turn: i32,
}

impl StagedAttack {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "attack", "save" => self.save.display().to_string(), "unit" => self.unit, "enemy" => self.enemy, "x" => self.x, "y" => self.y, "turn" => self.turn }
    }
}

/// Writes a [`StagedAttack`] into `dir` (a game directory).
pub fn attack(dir: &Path) -> Result<StagedAttack, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    let barbarian = g.barbarian_player();
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    // An empty land plot near the capital for our warrior, and one next to it for theirs.
    let free = |g: &ffh_core::game::Game, p: ffh_core::ids::PlotIdx| {
        !g.plot_is_water(p) && !g.plot_is_impassable(p) && g.map.plots[p].units.is_empty() && g.map.plots[p].plot_city.is_none()
    };
    for r in 1..4 {
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)] {
            let Some(p) = g.plot_xy(cx, cy, dx, dy) else { continue };
            if !free(g, p) {
                continue;
            }
            for (ex, ey) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                let (px, py) = (g.map.plots[p].x, g.map.plots[p].y);
                let Some(q) = g.plot_xy(px, py, ex, ey) else { continue };
                if !free(g, q) || g.map.plots[q].owner.is_some_and(|o| o != h) {
                    continue;
                }
                let (qx, qy) = (g.map.plots[q].x, g.map.plots[q].y);
                let unit = g.player_init_unit(h, warrior, px, py, None, None);
                let enemy = g.player_init_unit(barbarian, warrior, qx, qy, None, None);
                if g.unit_can_move_or_attack_into(unit, q, false) {
                    let paths = s.save("attack").map_err(|e| format!("save: {e:?}"))?;
                    return Ok(StagedAttack { save: paths.save, unit, enemy, x: qx, y: qy, turn: s.g.game_turn() });
                }
                g.unit_kill(enemy, false, None);
                g.unit_kill(unit, false, None);
            }
        }
    }
    Err("no two free plots near the capital".into())
}

/// Writes a [`StagedAutoMoves`] into `dir` (a game directory).
pub fn auto_moves(dir: &Path) -> Result<StagedAutoMoves, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 20, 3)?;
    let h = s.human;
    let g = &mut s.g;
    let barbarian = g.barbarian_player();
    for u in g.players[barbarian].units.clone() {
        g.unit_kill(u, false, None);
    }
    // A land group of ours and a destination two or more turns away (found with a finder of
    // our own, as the interface does).
    let mut target = None;
    'search: for &grp in &g.players[h].groups {
        let head = g.groups[grp].units[0];
        if g.unit_get_domain_type(head) != DomainType::DOMAIN_LAND || !g.group_ready_to_move(grp, true) {
            continue;
        }
        let (x, y) = (g.units[head].x, g.units[head].y);
        let mut finder = PathFinder::new(FinderKind::Path);
        finder.set_group(Some(grp));
        for r in 3..8 {
            for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)] {
                let Some(p) = g.plot_xy(x, y, dx, dy) else { continue };
                let (tx, ty) = (g.map.plots[p].x, g.map.plots[p].y);
                if finder.generate_path(g, x, y, tx, ty, false, 0) && finder.path_turns().is_some_and(|t| t >= 2) {
                    target = Some((grp, tx, ty));
                    break 'search;
                }
            }
        }
    }
    let (grp, tx, ty) = target.ok_or("no land group with a destination two turns away")?;
    let mover = g.groups[grp].units[0];
    for other in g.players[h].groups.clone() {
        if other != grp && g.group_ready_to_move(other, true) {
            g.group_set_activity_type(other, ActivityType::ACTIVITY_SLEEP);
        }
    }
    // On a free plot near the capital, alone: the capital holds the starting squads (docs/START.md),
    // and a click on their plot selects them.
    let &(cx, cy) = free_plots_near_capital(g, h)?.first().ok_or("no free plot near the capital")?;
    let ready = g.player_init_unit(h, d.t::<UnitType>("UNIT_WARRIOR"), cx, cy, None, None);
    let turn = g.game_turn();
    g.group_insert_at_end_mission_queue(grp, MissionData { mission_type: MissionType::MISSION_MOVE_TO, data1: tx, data2: ty, flags: 0, push_turn: turn }, false);
    let ready_group = g.units[ready].group.ok_or("the new warrior has no group")?;
    if crate::decision::ready_groups(g, h) != [ready_group] {
        return Err("more than the new warrior is ready".into());
    }
    if !g.player_has_auto_unit(h) {
        return Err("the mover has no orders to continue".into());
    }
    let from = (g.units[mover].x, g.units[mover].y);
    let paths = s.save("automoves").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedAutoMoves { save: paths.save, ready, mover, from, turn })
}

/// A saved game at a human control point (a duel at turn 1 whose capital is on the coast)
/// where a new warrior `unit` stands in the capital at (`x`, `y`) with two new triremes
/// `transports` it can load into: the `load` action asks which one (the LOADUNIT picker,
/// `confirm load_unit`), answered with `do_command COMMAND_LOAD_UNIT`, `data1` = the
/// transport's owner and `data2` = its id (CvDLLButtonPopup LOADUNIT `OnOkClicked`).
pub struct StagedLoad {
    pub save: PathBuf,
    pub unit: UnitId,
    pub transports: Vec<UnitId>,
    pub x: i32,
    pub y: i32,
    pub turn: i32,
}

impl StagedLoad {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "load", "save" => self.save.display().to_string(), "unit" => self.unit, "transports" => self.transports.clone(),
            "x" => self.x, "y" => self.y, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedLoad`] into `dir` (a game directory): the first of a few fixed seeds whose
/// capital is on the coast.
pub fn load(dir: &Path) -> Result<StagedLoad, String> {
    let d = ffh_data::global();
    let trireme = d.t::<UnitType>("UNIT_TRIREME");
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    for seed in [4, 1, 2, 3, 5, 6, 7, 8, 9, 10] {
        let mut s = duel_at(dir, seed, 1)?;
        let h = s.human;
        let g = &mut s.g;
        let capital = *g.players[h].cities.first().ok_or("no city")?;
        if !g.city_is_coastal(capital, d.defines.min_water_size_for_ocean) {
            continue;
        }
        let (x, y) = (g.cities[capital].x, g.cities[capital].y);
        let transports = vec![g.player_init_unit(h, trireme, x, y, None, None), g.player_init_unit(h, trireme, x, y, None, None)];
        let unit = g.player_init_unit(h, warrior, x, y, None, None);
        let offered = crate::selection::load_targets(g, &[unit]);
        if offered != transports {
            return Err(format!("seed {seed}: the warrior can load into {offered:?}, not the two triremes {transports:?}"));
        }
        let paths = s.save("load").map_err(|e| format!("save: {e:?}"))?;
        return Ok(StagedLoad { save: paths.save, unit, transports, x, y, turn: s.g.game_turn() });
    }
    Err("no seed with a coastal capital".into())
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) where the human has met the
/// AI player `with` and is at peace with it, knows Currency (gold trading) and both have 100
/// gold: the diplomacy screen offers a trade whose tables hold gold both ways (a gift of gold is
/// accepted).
pub struct StagedTrade {
    pub save: PathBuf,
    pub with: PlayerId,
    pub turn: i32,
}

impl StagedTrade {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "trade", "save" => self.save.display().to_string(), "with" => self.with, "turn" => self.turn }
    }
}

/// Writes a [`StagedTrade`] into `dir` (a game directory).
pub fn trade(dir: &Path) -> Result<StagedTrade, String> {
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let with = s.g.civ_player_ids().find(|&p| p != h && s.g.players[p].alive).ok_or("no AI player")?;
    let g = &mut s.g;
    let (my, their) = (g.players[h].team, g.players[with].team);
    g.team_meet(my, their, false);
    // Gold trading (`CvTeam::isGoldTrading`: either side's tech with bGoldTrading, Currency).
    let currency = g.d.techs.keys().find(|&t| g.d.techs[t].gold_trading).ok_or("no gold-trading tech")?;
    g.team_set_has_tech(my, currency, true, Some(h), false, false);
    // Gold to trade (C++ `CvPlayer::setGold` is a plain setter).
    g.players[h].gold = 100;
    g.players[with].gold = 100;
    let paths = s.save("trade").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedTrade { save: paths.save, with, turn: s.g.game_turn() })
}

/// A Balseraph breakaway produced by The Sundering, met by its human parent and ready for
/// diplomacy. Exercises the actual faction birth and the new minor leader portraits.
pub fn breakaway(dir: &Path) -> Result<Json, String> {
    use ffh_core::ffh::cards::{sundering, world};

    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BALSERAPHS"))?;
    let human = s.human;
    let g = &mut s.g;
    while g.players[human].cities.len() < sundering::MIN_CITIES {
        let taken: Vec<_> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
        let land: Vec<_> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none_or(|p| p == human)).collect();
        let site = world::best_sites(g, &land, 1, None, &taken).first().copied().ok_or("no site for breakaway staging")?;
        let (x, y) = g.map.xy(site);
        g.player_init_city(human, x, y, true, true);
    }
    let with = world::next_player(g);
    sundering::fire_sundering(g);
    if !g.players.get(with).is_some_and(|p| p.alive && p.parent == Some(human)) {
        return Err("the staged civilization did not split".into());
    }
    let leader = g.player_get_leader_type(with).ok_or("no breakaway leader")?;
    if !g.d.leader_heads[leader].preferred_breakaway {
        return Err("the staged faction did not receive a preferred minor leader".into());
    }
    let (ours, theirs) = (g.players[human].team, g.players[with].team);
    g.team_meet(ours, theirs, false);
    let currency = g.d.t::<TechType>("TECH_CURRENCY");
    g.team_set_has_tech(ours, currency, true, Some(human), false, false);
    g.team_set_has_tech(theirs, currency, true, Some(with), false, false);
    g.players[human].gold = 100;
    g.players[with].gold = 100;
    let leader_type = g.d.type_name(leader).to_string();
    let paths = s.save("breakaway").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "breakaway", "save" => paths.save.display().to_string(), "with" => with, "leader" => leader_type, "turn" => s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) in which the AI player
/// `with` has just met the human and then declared war on it: its leader's two moments (first
/// contact, then the declaration, `AI_DIPLOCOMMENT_FIRST_CONTACT` and `_DECLARE_WAR`) are in the
/// sidecar, so a client that loads the save shows them; at war since this turn, it refuses to
/// talk.
pub struct StagedDiplomacy {
    pub save: PathBuf,
    pub with: PlayerId,
    pub turn: i32,
}

impl StagedDiplomacy {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "diplomacy", "save" => self.save.display().to_string(), "with" => self.with, "turn" => self.turn }
    }
}

/// Writes a [`StagedDiplomacy`] into `dir` (a game directory).
pub fn diplomacy(dir: &Path) -> Result<StagedDiplomacy, String> {
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let with = s.g.civ_player_ids().find(|&p| p != h && s.g.players[p].alive).ok_or("no AI player")?;
    let (my, their) = (s.g.players[h].team, s.g.players[with].team);
    if s.g.teams[my].has_met[their] {
        return Err("the human has met the AI already".into());
    }
    // As a unit of theirs coming into view would (`bNewDiplo`): the AI leader opens the screen.
    s.g.team_meet(their, my, true);
    s.g.team_declare_war(their, my, true, None);
    s.drain_log();
    if s.message_store().moments_total() != 2 {
        return Err(format!("{} leader moments, expected 2", s.message_store().moments_total()));
    }
    let paths = s.save("diplomacy").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedDiplomacy { save: paths.save, with, turn: s.g.game_turn() })
}

/// A saved game (docs/CRUSADE.md) at a human control point: a crusade against
/// AI player 1 (`target`) waits for the human's answer (`crusade`), the human has warriors to
/// lend in its capital, and AI player 2 (`ally`) is at war with the target (a loan can be
/// offered to it). Gold trading is known (loan payments).
pub struct StagedCrusade {
    pub save: PathBuf,
    pub crusade: u32,
    pub target: PlayerId,
    pub ally: PlayerId,
    pub turn: i32,
}

impl StagedCrusade {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "crusade", "save" => self.save.display().to_string(), "crusade" => self.crusade, "target" => self.target, "ally" => self.ally, "turn" => self.turn }
    }
}

/// Writes a [`StagedCrusade`] into `dir` (a game directory).
pub fn crusade(dir: &Path) -> Result<StagedCrusade, String> {
    let d = ffh_data::global();
    let mut ng = NewGame::new(d, 12);
    ng.opponents = 2;
    ng.world = d.t("WORLDSIZE_TINY");
    ng.options.push(GameOptionType::GAMEOPTION_NO_BARBARIANS);
    let opts = SessionOptions { saves_dir: Some(dir.to_path_buf()), autosave_keep: 0, journal: false, ..Default::default() };
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), opts).map_err(|e| format!("new game: {e:?}"))?;
    let advance = |s: &mut Session| match s.advance(&mut |_| {}) {
        Stop::Human => Ok(()),
        other => Err(format!("the game stopped: {other:?}")),
    };
    advance(&mut s)?;
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found).ok_or("no settler")?;
    match s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => return Err(format!("found -> {other:?}")),
    }
    for _ in 0..2 {
        match s.execute(&Command::EndTurn { force: true, declare_war: false }) {
            Ok(CmdOk::Applied { .. }) => advance(&mut s)?,
            other => return Err(format!("end turn -> {other:?}")),
        }
    }
    let (target, ally) = (PlayerId(1), PlayerId(2));
    let g = &mut s.g;
    let teams: Vec<_> = [h, target, ally].iter().map(|&p| g.players[p].team).collect();
    for &a in &teams {
        for &b in &teams {
            if a != b {
                g.team_meet(a, b, false);
            }
        }
    }
    let currency = d.techs.keys().find(|&t| d.techs[t].gold_trading).ok_or("no gold-trading tech")?;
    for &t in &teams {
        g.team_set_has_tech(t, currency, true, None, false, false);
    }
    g.players[h].gold = 300;
    g.players[ally].gold = 300;
    g.team_declare_war(teams[2], teams[1], false, None);
    let capital = *g.players[h].cities.first().ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    for _ in 0..3 {
        g.player_init_unit(h, warrior, cx, cy, Some(UnitAIType::UNITAI_ATTACK), None);
    }
    let id = g.crusade_call(ffh_core::crusade::CrusadeKind::Council(VoteSourceType(0)), teams[1], None, ffh_core::crusade::Objective::Term, 30, 5, &[h, ally]).ok_or("no Host slot")?;
    let paths = s.save("crusade").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedCrusade { save: paths.save, crusade: id.0, target, ally, turn: s.g.game_turn() })
}

/// Free land plots around the human's capital (nearest first), for staged units.
fn free_plots_near_capital(g: &ffh_core::game::Game, h: PlayerId) -> Result<Vec<(i32, i32)>, String> {
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let mut out = Vec::new();
    for r in 1..4 {
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)] {
            let Some(p) = g.plot_xy(cx, cy, dx, dy) else { continue };
            if !g.plot_is_water(p) && !g.plot_is_impassable(p) && g.map.plots[p].units.is_empty() && g.map.plots[p].plot_city.is_none() {
                out.push((g.map.plots[p].x, g.map.plots[p].y));
            }
        }
    }
    Ok(out)
}

/// A saved game at a human control point (turn 4 of a duel, seed 11, the Bannor) where a new
/// worker `worker` and a new scout `scout` of the human wait for orders on free plots near the
/// capital, and the human knows the techs for roads, farms and mines: the unit panel offers
/// their automate buttons (P7).
pub struct StagedAutomate {
    pub save: PathBuf,
    pub worker: UnitId,
    pub scout: UnitId,
    pub turn: i32,
}

impl StagedAutomate {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "automate", "save" => self.save.display().to_string(), "worker" => self.worker, "scout" => self.scout, "turn" => self.turn }
    }
}

/// Writes a [`StagedAutomate`] into `dir` (a game directory).
pub fn automate(dir: &Path) -> Result<StagedAutomate, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    let plots = free_plots_near_capital(g, h)?;
    let (&(wx, wy), &(sx, sy)) = (plots.first().ok_or("no free plot")?, plots.get(1).ok_or("no second free plot")?);
    let worker = g.player_init_unit(h, d.t::<UnitType>("UNIT_WORKER"), wx, wy, None, None);
    let scout = g.player_init_unit(h, d.t::<UnitType>("UNIT_SCOUT"), sx, sy, None, None);
    let paths = s.save("automate").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedAutomate { save: paths.save, worker, scout, turn: s.g.game_turn() })
}

/// `stage workers` (docs/WORKS.md): a saved game at a human control point (turn 4 of a duel, seed
/// 11, the Bannor) where a new worker `worker` of the human waits for orders on a free plot near
/// the capital. The human knows the techs for roads, farms and mines and Cartography (City
/// States), and a revolution costs it no anarchy (`max_anarchy_turns` 0), so adopting City States
/// on the civics screen automates the worker at once, with the rule's message.
pub fn workers(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING", "TECH_CARTOGRAPHY"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    g.players[h].max_anarchy_turns = 0;
    let &(wx, wy) = free_plots_near_capital(g, h)?.first().ok_or("no free plot")?;
    let worker = g.player_init_unit(h, d.t::<UnitType>("UNIT_WORKER"), wx, wy, None, None);
    let civic = d.t::<CivicType>("CIVIC_CITY_STATES");
    let paths = s.save("workers").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "workers", "save" => paths.save.display().to_string(), "worker" => worker, "civic" => Json::idx(civic), "turn" => s.g.game_turn() })
}

/// A ready explorer on an ordinary or epic lair, arranged to roll Big bad. The two
/// encounters can be compared in the real blocking dialog without searching a random map.
pub fn lair(dir: &Path, epic: bool) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 1, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let &(x, y) = free_plots_near_capital(g, h)?.first().ok_or("no free plot")?;
    let unit = g.player_init_unit(h, d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
    let plot = g.unit_plot(unit);
    let site = if epic { "BROKEN_SEPULCHER" } else { "RUINS" };
    g.plot_set_improvement_type(plot, Some(d.t::<ImprovementType>(&format!("IMPROVEMENT_{site}"))));
    let spell = d.t::<SpellType>(&format!("SPELL_EXPLORE_LAIR_{site}"));
    let barbarian = g.players[g.barbarian_player()].team;
    g.team_declare_war(g.players[h].team, barbarian, false, None);
    g.soren_rand = ffh_core::rng::Rng::new(0);
    if !g.unit_can_cast(unit, spell, false) {
        return Err("staged explorer cannot cast Explore Lair".into());
    }
    let kind = if epic { "lair-epic" } else { "lair" };
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "unit" => unit, "spell" => Json::idx(spell), "x" => x, "y" => y, "turn" => s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) with the decks in play
/// (docs/CARDS.md): the human knows the Starmetal Meteor and Legacy of Kings cards (spells
/// `meteor` and `legacy`, the top bar's card spells, cast at a plot and at a choice) and Mithril
/// Working (the meteor's Mithril shows); its Great Bard `bard`, in the capital, holds the Anointed
/// Champion card with its need (Arete) missing; the Armageddon events of `stage_event`,
/// with the Champion `champion` on the site at `site`; and for the Armageddon screen's lifeboat progress the capital has one of the two
/// lesser towers the Tower of Mastery needs and the altar's first stage, the rival's capital the
/// altar's second.
pub struct StagedCards {
    pub save: PathBuf,
    pub bard: UnitId,
    pub meteor: SpellType,
    pub legacy: SpellType,
    pub champion: UnitId,
    pub site: (i32, i32),
    pub turn: i32,
}

impl StagedCards {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "cards", "save" => self.save.display().to_string(), "bard" => self.bard,
            "meteor" => Json::idx(self.meteor), "legacy" => Json::idx(self.legacy),
            "champion" => self.champion, "site" => crate::jarr![self.site.0, self.site.1], "turn" => self.turn,
        }
    }
}

/// The Armageddon events of [`cards`]: the counter at 42, the events at 20 and 30 over (one
/// cleansed, one failed), and the Volcanic Spring under way on a free plot near the capital, its
/// guards gone and a Champion of `h` on it. Returns the Champion and the plot.
fn stage_event(g: &mut ffh_core::game::Game, h: PlayerId) -> Result<(UnitId, (i32, i32)), String> {
    use ffh_core::deck::doom::DoomState;
    if !g.doom.dealt {
        g.doom_deal();
    }
    g.global_counter = g.global_counter_limit * 42 / 100;
    for (threshold, state) in [(20, DoomState::Cleansed), (30, DoomState::Failed)] {
        if let Some(s) = g.doom.slots.iter_mut().find(|s| s.threshold == threshold && s.card.is_some()) {
            s.state = state;
        }
    }
    let free = free_plots_near_capital(g, h)?;
    let site = free.iter().filter_map(|&(x, y)| g.map.plot_xy(x, y)).rfind(|&q| g.map.plots[q].improvement_type.is_none()).ok_or("no free plot for the site")?;
    let slot = g.doom_put("DOOM_VOLCANIC_SPRING", 0, site);
    g.doom_start(slot);
    for u in g.doom.slots[slot].guards.clone() {
        g.unit_kill(u, false, None);
    }
    let (x, y) = g.map.xy(site);
    let champion = g.player_init_unit(h, g.d.t::<UnitType>("UNIT_CHAMPION"), x, y, None, None);
    if let Some(r) = g.unit_doom_act_refusal(champion, false) {
        return Err(format!("the event cannot be cleansed: {r:?}"));
    }
    Ok((champion, (x, y)))
}

/// A saved game whose next turn starts the Armageddon event `key` (`DOOM_BLIGHT`, or
/// `DOOM_FOUR_HORSEMEN:2` for the stage of a card with several) near the human's capital, the events
/// before it cleansed: its dialog, top bar and map.
pub fn doom_event(dir: &Path, key: &str) -> Result<Json, String> {
    use ffh_core::deck::{doom::DoomState, doom_cards::CARDS};
    let (key, stage) = key.split_once(':').map_or((key, 0), |(k, s)| (k, s.parse().unwrap_or(0)));
    let card = CARDS.iter().find(|c| c.key == key && stage < c.stages.len()).ok_or_else(|| format!("no event {key} with stage {stage}"))?;
    let threshold = card.stages[stage];
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    if !g.doom.dealt {
        g.doom_deal();
    }
    let free = free_plots_near_capital(g, h)?;
    let site = free.iter().filter_map(|&(x, y)| g.map.plot_xy(x, y)).rfind(|&q| g.map.plots[q].improvement_type.is_none()).ok_or("no free plot for the site")?;
    g.doom_put(key, stage, site);
    for slot in g.doom.slots.iter_mut().filter(|x| x.threshold < threshold) {
        slot.state = if slot.card.is_some() { DoomState::Cleansed } else { slot.state };
    }
    g.global_counter = g.global_counter_limit * threshold / 100;
    let (x, y) = g.map.xy(site);
    let paths = s.save("doom").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "doom", "event" => key, "save" => paths.save.display().to_string(), "site" => crate::jarr![x, y], "turn" => s.g.game_turn() })
}

/// Writes a [`StagedCards`] into `dir` (a game directory).
pub fn cards(dir: &Path) -> Result<StagedCards, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    for t in ["TECH_CARD_STARMETAL_METEOR", "TECH_CARD_LEGACY_OF_KINGS", "TECH_MITHRIL_WORKING"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    // The bard alone on its plot (a click there selects it).
    let &(x, y) = free_plots_near_capital(g, h)?.first().ok_or("no free plot")?;
    let civ = g.player_get_civilization_type(h).ok_or("no civilization")?;
    let bard_type = d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_ARTIST")).ok_or("no Great Bard")?;
    let bard = g.player_init_unit(h, bard_type, x, y, None, None);
    // The Armageddon events: the one at 20 cleansed, the one at 30 failed, the Volcanic
    // Spring under way at Standing Stones put near the capital, with the human's Champion on them.
    let (champion, site) = stage_event(g, h)?;
    // The Armageddon screen's lifeboat progress: the human has one of the two lesser towers the
    // Tower of Mastery needs and the altar's first stage; the rival, not met yet, the altar's
    // second.
    let capital = g.players[h].capital_city.ok_or("no capital")?;
    g.cities[capital].wonder = Some(d.t::<TechType>("TECH_CARD_ELEMENTAL_FOUNDRY"));
    for b in ["BUILDING_ELEMENTAL_FOUNDRY", "BUILDING_TOWER_OF_DIVINATION", "BUILDING_ALTAR_OF_THE_LUONNOTAR"] {
        g.city_set_num_real_building(capital, d.t::<BuildingType>(b), 1);
    }
    let rival = g.civ_player_ids().find(|&p| p != h && g.players[p].alive).and_then(|p| g.players[p].capital_city).ok_or("the rival has no capital")?;
    g.city_set_num_real_building(rival, d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED"), 1);
    let paths = s.save("cards").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedCards {
        save: paths.save,
        bard,
        meteor: d.t::<SpellType>("SPELL_STARMETAL_METEOR"),
        legacy: d.t::<SpellType>("SPELL_LEGACY_OF_KINGS"),
        champion,
        site,
        turn: s.g.game_turn(),
    })
}

/// `stage corruption` (docs/ARMAGEDDON_EVENTS.md, "Corruption"): [`stage_event`]'s duel, whose human
/// follows the Octopus Overlords and knows their technologies: its `champion` on the failing seal at
/// `site` can corrupt it. The seal at 30 was corrupted by the human; with `raised` the one at 20 too, and
/// the `capital` has completed the Raising of Carcosa (`carcosa`, its tile; else null).
pub fn corruption(dir: &Path, raised: bool) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_HIPPUS"))?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    for t in [ffh_core::deck::doom::CORRUPTION_TECH, "TECH_MIND_STAPLING"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    let religion = d.t::<ReligionType>(ffh_core::deck::doom::CORRUPTION_RELIGION);
    let capital = g.players[h].capital_city.ok_or("no capital")?;
    g.city_set_has_religion(capital, religion, true, false, false);
    g.player_set_last_state_religion(h, Some(religion));
    if !g.player_can_corrupt(h) {
        return Err("the human cannot corrupt seals".into());
    }
    let (champion, site) = stage_event(g, h)?;
    for slot in g.doom.slots.iter_mut().filter(|x| x.card.is_some() && (x.threshold == 30 || raised && x.threshold == 20)) {
        slot.state = ffh_core::deck::doom::DoomState::Failed;
        slot.by = Some(h);
        slot.corrupted = true;
    }
    if raised {
        g.ev_project_built(capital, g.carcosa_ritual().ok_or("no ritual")?);
    }
    let carcosa = g.armageddon.lifeboats.first().map(|l| g.map.xy(l.plot));
    if raised != carcosa.is_some() {
        return Err("Carcosa is not as staged".into());
    }
    let kind = if raised { "corruption-raised" } else { "corruption" };
    let turn = g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! {
        "stage" => kind, "save" => paths.save.display().to_string(), "champion" => champion, "site" => crate::jarr![site.0, site.1],
        "capital" => capital, "carcosa" => carcosa.map(|(x, y)| crate::jarr![x, y]), "turn" => turn,
    })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) with waypoints
/// (docs/ARMIES.md): the human's `capital` (no waypoint), a second city `city` 5 to 7 plots away
/// whose waypoint is `army`, two warriors standing in the field 3 plots from the capital, and
/// `unit`, a warrior `city` trained, on its way to the army.
pub struct StagedWaypoints {
    pub save: PathBuf,
    pub army: ffh_core::ids::ArmyId,
    pub capital: ffh_core::ids::CityId,
    pub city: ffh_core::ids::CityId,
    pub unit: UnitId,
    pub turn: i32,
}

impl StagedWaypoints {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "waypoints", "save" => self.save.display().to_string(), "army" => self.army, "capital" => self.capital,
            "city" => self.city, "unit" => self.unit, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedWaypoints`] into `dir` (a game directory).
pub fn waypoints(dir: &Path) -> Result<StagedWaypoints, String> {
    use ffh_core::army::Waypoint;
    let d = ffh_data::global();
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let area = g.map.plots[g.city_plot(capital)].area;
    let open = |g: &ffh_core::game::Game, q: ffh_core::ids::PlotIdx| g.map.plots[q].area == area && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none() && !g.plot_is_impassable(q);
    let mut site = None;
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let dist = g.plot_distance(x, y, cx, cy);
        if (5..=7).contains(&dist) && open(g, q) && g.player_can_found(h, x, y, false) && site.map_or(true, |(b, _, _)| dist < b) {
            site = Some((dist, x, y));
        }
    }
    let (_, x, y) = site.ok_or("no city site 5 to 7 plots from the capital")?;
    let city = g.player_init_city(h, x, y, true, true);
    // The army in the field: 3 plots from the capital, farther from the second city.
    let field = g
        .map
        .plot_ids()
        .filter(|&q| open(g, q))
        .map(|q| g.map.xy(q))
        .filter(|&(fx, fy)| g.plot_distance(fx, fy, cx, cy) == 3 && g.plot_distance(fx, fy, x, y) >= 5)
        .min_by_key(|&(fx, fy)| (fy, fx))
        .ok_or("no plot in the field for the army")?;
    let w = d.t::<UnitType>("UNIT_WARRIOR");
    let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(h, w, field.0, field.1, None, None)).collect();
    let army = g.army_form(h, &units)?;
    g.city_set_waypoint(h, city, Some(Waypoint::Army(army)))?;
    // The second city finishes a warrior: it sets out for the army.
    g.city_push_order(city, OrderType::ORDER_TRAIN, w.idx() as i32, -1, false, false, false, false);
    g.cities[city].unit_production[w] = g.city_production_needed_unit(city, w);
    let before = g.players[h].units.clone();
    g.city_pop_order(city, 0, true, false);
    let unit = g.players[h].units.iter().copied().find(|u| !before.contains(u)).ok_or("no new unit")?;
    if g.units[unit].waypoint.is_none() {
        return Err("the new unit is not on its way to the army".into());
    }
    // Its own production next (else its screen opens as the production prompt).
    g.city_push_order(city, OrderType::ORDER_TRAIN, w.idx() as i32, -1, false, false, false, false);
    g.player_army_sync(h);
    let paths = s.save("waypoints").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedWaypoints { save: paths.save, army, capital, city, unit, turn: s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11) under a governed government
/// (docs/GOVERNORS.md): the human has adopted Aristocracy, so its `capital` and a second city
/// `city` (5 to 7 plots away) are governed, each with a governor and a role; its `army` of two
/// warriors stands next to the capital.
pub struct StagedGovernors {
    pub save: PathBuf,
    pub army: ffh_core::ids::ArmyId,
    pub capital: ffh_core::ids::CityId,
    pub city: ffh_core::ids::CityId,
    /// `stage governors-mixed`: the city run by hand.
    pub hand_run: Option<ffh_core::ids::CityId>,
    pub turn: i32,
}

impl StagedGovernors {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => if self.hand_run.is_some() { "governors-mixed" } else { "governors" }, "save" => self.save.display().to_string(), "army" => self.army, "capital" => self.capital,
            "city" => self.city, "hand_run" => self.hand_run, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedGovernors`] into `dir` (a game directory).
pub fn governors(dir: &Path) -> Result<StagedGovernors, String> {
    governors_scene(dir, false)
}

/// `stage governors-mixed`: a mixed empire under Republic (docs/GOVERNORS.md, "Who runs cities"):
/// the scene of [`governors`] with a third city, the `capital` and `city` handed to governors and
/// the third (`hand_run`) run by hand; the human knows Cartography (City States can be adopted).
pub fn governors_mixed(dir: &Path) -> Result<StagedGovernors, String> {
    governors_scene(dir, true)
}

fn governors_scene(dir: &Path, mixed: bool) -> Result<StagedGovernors, String> {
    let d = ffh_data::global();
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let area = g.map.plots[g.city_plot(capital)].area;
    let mut site = None;
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let dist = g.plot_distance(x, y, cx, cy);
        if (5..=7).contains(&dist) && g.map.plots[q].area == area && g.player_can_found(h, x, y, false) && g.map.plots[q].units.is_empty() && site.map_or(true, |(b, _, _)| dist < b) {
            site = Some((dist, x, y));
        }
    }
    let (_, x, y) = site.ok_or("no city site 5 to 7 plots from the capital")?;
    let city = g.player_init_city(h, x, y, true, true);
    let w = d.t::<UnitType>("UNIT_WARRIOR");
    let &(ax, ay) = free_plots_near_capital(g, h)?.first().ok_or("no free plot near the capital")?;
    let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(h, w, ax, ay, None, None)).collect();
    let army = g.army_form(h, &units)?;
    let mut hand_run = None;
    if mixed {
        let third = g
            .map
            .plot_ids()
            .map(|q| g.map.xy(q))
            .filter(|&(x, y)| g.map.plots[g.map.plot_xy(x, y).unwrap()].area == area && g.player_can_found(h, x, y, false))
            .filter(|&(x, y)| g.players[h].cities.iter().all(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) >= 4))
            .min_by_key(|&(x, y)| (g.plot_distance(x, y, cx, cy), x, y))
            .ok_or("no site for a third city")?;
        let third = g.player_init_city(h, third.0, third.1, true, true);
        // Its own production (else its screen opens as the production prompt).
        g.city_push_order(third, OrderType::ORDER_TRAIN, w.idx() as i32, -1, false, false, false, false);
        hand_run = Some(third);
        let republic = d.t::<CivicType>("CIVIC_REPUBLIC");
        let option = d.civics[republic].civic_option_type.ok_or("no civic option")?;
        g.player_set_civics(h, option, Some(republic));
        g.player_set_city_governed(h, capital, true)?;
        g.player_set_city_governed(h, city, true)?;
        let team = g.players[h].team;
        let cartography = d.t::<TechType>("TECH_CARTOGRAPHY");
        g.team_set_has_tech(team, cartography, true, Some(h), false, false);
    } else {
        let aristocracy = d.t::<CivicType>("CIVIC_ARISTOCRACY");
        let option = d.civics[aristocracy].civic_option_type.ok_or("no civic option")?;
        g.player_set_civics(h, option, Some(aristocracy));
    }
    if !g.city_is_governed(capital) || !g.city_is_governed(city) || hand_run.is_some_and(|c| g.city_is_governed(c)) {
        return Err("the cities are not run as the scene needs".into());
    }
    g.player_army_sync(h);
    let paths = s.save(if mixed { "governors-mixed" } else { "governors" }).map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedGovernors { save: paths.save, army, capital, city, hand_run, turn: s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel, seed 11, armies and engagements on)
/// with an engagement to fight (docs/ENGAGEMENTS.md): the human's `army` (`units`: two Axemen, an
/// Archer, a Horseman and a Warrior) stands next to `city` at (`x`, `y`), a size-3 AI city of a
/// team at war with the human, held by `defenders` (a Warrior, an Archer and a Warrior); the
/// human's `capital`. Moving the army onto the city opens the battle plan in the browser client;
/// `engage {army, to}` fights it.
pub struct StagedEngagement {
    pub save: PathBuf,
    pub army: ffh_core::ids::ArmyId,
    pub units: Vec<UnitId>,
    pub city: ffh_core::ids::CityId,
    pub x: i32,
    pub y: i32,
    pub defenders: Vec<UnitId>,
    pub capital: ffh_core::ids::CityId,
    pub turn: i32,
}

impl StagedEngagement {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "engagement", "save" => self.save.display().to_string(), "army" => self.army, "units" => self.units.clone(),
            "city" => self.city, "x" => self.x, "y" => self.y, "defenders" => self.defenders.clone(), "capital" => self.capital, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedEngagement`] into `dir` (a game directory).
pub fn engagement(dir: &Path) -> Result<StagedEngagement, String> {
    engagement_of(dir, "engagement", &[])
}

/// [`engagement`] with innate battle spells (docs/ENGAGEMENTS.md, "Battle spells"): the army's
/// Archer holds Fire I and its first Axeman Enchantment I, so as the battle opens the Axeman casts
/// Keen Edge and the Archer Firebolt, neither having a spell action. Saved as
/// `engagement-innate`.
pub fn engagement_innate(dir: &Path) -> Result<Json, String> {
    let mut j = engagement_of(dir, "engagement-innate", &[(2, "PROMOTION_FIRE1"), (0, "PROMOTION_ENCHANTMENT1")])?.to_json();
    j.set("stage", "engagement-innate");
    Ok(j)
}

/// [`engagement`] saved as `kind`, the army's units (by index) holding the promotions `promote`.
fn engagement_of(dir: &Path, kind: &str, promote: &[(usize, &str)]) -> Result<StagedEngagement, String> {
    use ffh_core::engagement::WarTest;
    let d = ffh_data::global();
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no city of the human's")?;
    let (city, owner) = g.cities.iter().find(|(_, c)| c.owner != h && !g.player_is_barbarian(c.owner)).map(|(id, c)| (id, c.owner)).ok_or("no AI city")?;
    g.city_set_population(city, 3);
    let city_plot = g.city_plot(city);
    for u in g.map.plots[city_plot].units.clone() {
        g.unit_kill(u, false, None);
    }
    let (my, their) = (g.players[h].team, g.players[owner].team);
    g.team_meet(my, their, false);
    g.team_declare_war(my, their, false, None);
    let (cx, cy) = (g.cities[city].x, g.cities[city].y);
    let ty = |n: &str| d.t::<UnitType>(n);
    let defenders: Vec<UnitId> = ["UNIT_WARRIOR", "UNIT_ARCHER", "UNIT_WARRIOR"].iter().map(|n| g.player_init_unit(owner, ty(n), cx, cy, None, None)).collect();
    let kinds = ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_HORSEMAN", "UNIT_WARRIOR"];
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
        let Some(p) = g.plot_xy(cx, cy, dx, dy) else { continue };
        if g.plot_is_water(p) || g.plot_is_impassable(p) || !g.map.plots[p].units.is_empty() || g.map.plots[p].plot_city.is_some() {
            continue;
        }
        let (px, py) = (g.map.plots[p].x, g.map.plots[p].y);
        let units: Vec<UnitId> = kinds.iter().map(|n| g.player_init_unit(h, ty(n), px, py, None, None)).collect();
        if g.engage_attackers(h, p, city_plot, WarTest::AtWar).len() == units.len() && !g.engage_defenders(city_plot, h, &units, WarTest::AtWar).is_empty() {
            for &(k, name) in promote {
                g.unit_set_has_promotion(units[k], d.t::<PromotionType>(name), true);
            }
            let army = g.army_form(h, &units)?;
            g.player_army_sync(h);
            // The scene's battle is the first of the save: the reports of the battles the starting
            // squads fought on the way here (docs/START.md) are not part of it.
            g.battle_reports.clear();
            let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
            return Ok(StagedEngagement { save: paths.save, army, units, city, x: cx, y: cy, defenders, capital, turn: s.g.game_turn() });
        }
        for u in units {
            g.unit_kill(u, false, None);
        }
    }
    Err("no plot to attack the city from".into())
}

/// The four wild factions (docs/BARBARIANS.md, "Four factions") in view of the human's capital, on
/// turn 4 of a duel: a stack of each on a tile of its own near it, in the order of
/// `Game::wild_players`; `stacks` are their tiles.
pub fn wild_factions(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    let units: [&[&str]; 4] = [&["UNIT_SKELETON"; 3], &["UNIT_LION"], &["UNIT_STEPHANOS"], &["UNIT_WRAITH"; 3]];
    let mut stacks: Vec<Json> = Vec::new();
    let free = free_plots_near_capital(g, h)?;
    if free.len() < units.len() {
        return Err("no four free plots near the capital".into());
    }
    for ((&(x, y), owner), names) in free.iter().zip(g.wild_players()).zip(units) {
        for n in names {
            g.player_init_unit(owner, d.t::<UnitType>(n), x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        stacks.push(crate::jobj! { "x" => x, "y" => y });
    }
    let paths = s.save("wild-factions").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "wild-factions", "save" => paths.save.display().to_string(), "stacks" => stacks })
}

/// A barbarian band (docs/BARBARIANS.md) of four in view of the human's capital: a saved game at
/// a human control point (turn 4 of a duel, seed 11), the band made by the rules' own band code
/// (`create_barbarian_band_at`) two or three plots from the capital, the barbarians knowing Archery so
/// the band has a back unit; `units` are the band's, `x`, `y` its plot; a Barrow (a lair of
/// non-animals: it spawns Bands) on `lx`, `ly`.
pub fn barbarian_band(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    let bt = g.barbarian_team();
    let barbarian = g.barbarian_player();
    g.team_set_has_tech(bt, d.t::<TechType>("TECH_ARCHERY"), true, Some(barbarian), false, false);
    let &(x, y) = free_plots_near_capital(g, h)?.iter().find(|&&(x, y)| {
        let capital = g.players[h].cities[0];
        g.plot_distance(x, y, g.cities[capital].x, g.cities[capital].y) >= 2
    }).ok_or("no free plot two or three from the capital")?;
    let plot = g.map.plot_xy(x, y).ok_or("off the map")?;
    let units = g.create_barbarian_band_at(plot, 4);
    if units.len() != 4 {
        return Err(format!("a band of {} made", units.len()));
    }
    // A Barrow (a lair of Skeletons, which spawns Bands) on another free plot near the capital.
    let &(lx, ly) = free_plots_near_capital(g, h)?.iter().filter(|&&(fx, fy)| (fx, fy) != (x, y) && g.plot_distance(fx, fy, x, y) >= 2).last().ok_or("no free plot for the lair")?;
    let lair = g.map.plot_xy(lx, ly).ok_or("off the map")?;
    g.plot_set_improvement_type(lair, Some(d.t::<ImprovementType>("IMPROVEMENT_BARROW")));
    let turn = s.g.game_turn();
    let paths = s.save("barbarian-band").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "barbarian-band", "save" => paths.save.display().to_string(), "units" => units, "x" => x, "y" => y, "lx" => lx, "ly" => ly, "turn" => turn })
}

/// A saved game at a human control point (turn 3 of a duel, seed 15) where both players run a
/// council's civic, the human's team is its secretary general, and the secretary's election
/// (BUTTONPOPUP_CHOOSEELECTION) waits for the human: `pending.elections` holds `selection` (P7).
pub struct StagedElection {
    pub save: PathBuf,
    pub selection: VoteId,
    pub turn: i32,
}

impl StagedElection {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "election", "save" => self.save.display().to_string(), "selection" => self.selection, "turn" => self.turn }
    }
}

/// Writes a [`StagedElection`] into `dir` (a game directory).
pub fn election(dir: &Path) -> Result<StagedElection, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 15, 3)?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    let mut council = None;
    for name in ["DIPLOVOTE_OVERCOUNCIL", "DIPLOVOTE_UNDERCOUNCIL"] {
        let vs = d.t::<VoteSourceType>(name);
        let Some(civic) = d.vote_sources[vs].civic else { continue };
        if let Some(t) = d.civics[civic].tech_prereq {
            g.team_set_has_tech(team, t, true, Some(h), false, false);
        }
        if g.player_can_do_civics(h, Some(civic)) {
            council = Some((vs, civic));
            break;
        }
    }
    let (vs, civic) = council.ok_or("no council the human can join")?;
    let option = d.civics[civic].civic_option_type.ok_or("a civic without an option")?;
    for p in g.civ_player_ids().collect::<Vec<_>>() {
        if g.players[p].alive {
            g.player_set_civics(p, option, Some(civic));
        }
    }
    let sg = d.votes.keys().find(|&v| d.votes[v].secretary_general && d.votes[v].vote_source_type[vs]).ok_or("no secretary general vote")?;
    g.vote_outcome[sg] = ffh_core::structs::PlayerVote(team.0 as i32);
    g.vote_timer[vs] = 0;
    g.secretary_general_timer[vs] = 5;
    let before: Vec<VoteId> = g.vote_selections.iter().map(|v| v.id).collect();
    g.do_vote_selection();
    let selection = g.vote_selections.iter().map(|v| v.id).find(|id| !before.contains(id)).ok_or("no election to hold")?;
    let paths = s.save("election").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedElection { save: paths.save, selection, turn: s.g.game_turn() })
}

/// A saved game at a human control point in a real mid-game world, for the 3D renderer's vertical
/// slice (docs/R3D.md): seed 11 (or the next seed, up to 30, while an AI change leaves no evil
/// civilization holding a capital at turn 200), a standard map at low sea level, the human playing the Ljosalfar
/// against six AI civilizations, 200 turns of AI autoplay; then the heartland of the evil
/// civilization with the most cities is corrupted by FfH2's own hell rule -- every land plot it
/// owns within two plots of its capital takes the plot counter an Infernal owner gives its plots
/// each turn (`plot_change_plot_counter(p, 100)`, CvGameUtils.doHellTerrain's Infernal branch):
/// the terrains turn to their hell forms and the resources to their hell kinds, as in play.
pub struct StagedCorrupt {
    pub save: PathBuf,
    /// The corrupted civilization and its capital.
    pub player: PlayerId,
    pub x: i32,
    pub y: i32,
    /// Plots whose counter was raised.
    pub plots: usize,
    pub turn: i32,
    /// The game's seed (11 unless that seed had no evil civilization with a capital).
    pub seed: u32,
}

impl StagedCorrupt {
    pub fn to_json(&self) -> Json {
        crate::jobj! { "stage" => "corrupt", "save" => self.save.display().to_string(), "player" => self.player.0 as i64, "x" => self.x, "y" => self.y, "plots" => self.plots as i64, "turn" => self.turn, "seed" => self.seed as i64 }
    }
}

pub fn corrupt(dir: &Path) -> Result<StagedCorrupt, String> {
    // The AI decides which civilizations live to turn 200: when an AI change leaves seed 11 with no
    // evil civilization holding a capital, the next seed that has one is staged instead.
    let mut last = String::new();
    for seed in 11..=30 {
        match corrupt_seed(dir, seed) {
            Ok(s) => return Ok(s),
            Err(e) if e == NO_EVIL => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(format!("{last} (seeds 11-30)"))
}

const NO_EVIL: &str = "no evil civilization with a capital";

fn corrupt_seed(dir: &Path, seed: u32) -> Result<StagedCorrupt, String> {
    let d = ffh_data::global();
    let mut ng = NewGame::new(d, seed);
    ng.opponents = 6;
    ng.world = d.t("WORLDSIZE_STANDARD");
    ng.sea_level = d.t("SEALEVEL_LOW");
    ng.civ = Some(d.t::<CivilizationType>("CIVILIZATION_LJOSALFAR"));
    let opts = SessionOptions { saves_dir: Some(dir.to_path_buf()), autosave_keep: 0, journal: false, ..Default::default() };
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), opts).map_err(|e| format!("new game: {e:?}"))?;
    let advance = |s: &mut Session| match s.advance(&mut |_| {}) {
        Stop::Human => Ok(()),
        other => Err(format!("the game stopped: {other:?}")),
    };
    advance(&mut s)?;
    match s.execute(&Command::AutoPlay { turns: 200 }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => return Err(format!("autoplay -> {other:?}")),
    }
    advance(&mut s)?;
    let evil = d.t::<AlignmentType>("ALIGNMENT_EVIL");
    let g = &mut s.g;
    let player = g
        .player_ids()
        .filter(|&p| g.players[p].alive && g.players[p].alignment == Some(evil) && g.player_get_capital_city(p).is_some())
        .max_by_key(|&p| (g.players[p].cities.len(), std::cmp::Reverse(p.0)))
        .ok_or(NO_EVIL.to_string())?;
    let capital = g.player_get_capital_city(player).ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let mut plots = 0;
    for p in g.map.plot_ids() {
        let (x, y) = g.map.xy(p);
        if g.plot_distance(x, y, cx, cy) <= 2 && g.map.plots[p].owner == Some(player) && !g.plot_is_water(p) {
            g.plot_change_plot_counter(p, 100);
            plots += 1;
        }
    }
    let turn = s.g.game_turn();
    let paths = s.save("corrupt").map_err(|e| format!("save: {e:?}"))?;
    Ok(StagedCorrupt { save: paths.save, player, x: cx, y: cy, plots, turn, seed })
}

/// A saved game at a human control point (turn 1 of a duel; the first of a few fixed seeds whose
/// capital is on the coast, with two seas near it that it does not touch) for the sea
/// (docs/NAVAL.md, section 10), the plots within 16 of the capital revealed. Phase 1: a Trireme
/// next to the capital (`near`, in range), a Trireme just out of range and worn (`far`, 14 turns at
/// sea), a Warrior in boats near the coast (`boats`) and a Warrior on land next to the water
/// (`walker`). Phase 2 (named seas), at war with the other civilization: every sea the capital
/// touches held by its patrols (two Triremes on Patrol next to the capital in each: `held`, the
/// capital blockaded), the nearest other sea held by a Trireme of the human's on Patrol (`yours`,
/// `patrol`), the next contested by a Trireme of each side on Patrol side by side (`contested`,
/// `rival`, `enemy`), and a Galleon of the human's in `yours` whose lane to the capital is cut in
/// a held sea (`transport`).
pub struct StagedSea {
    pub save: PathBuf,
    pub capital: ffh_core::ids::CityId,
    pub near: UnitId,
    pub far: UnitId,
    pub boats: UnitId,
    pub walker: UnitId,
    pub held: Vec<ffh_core::ids::SeaId>,
    pub yours: ffh_core::ids::SeaId,
    pub contested: ffh_core::ids::SeaId,
    pub patrol: UnitId,
    pub rival: UnitId,
    pub enemy: UnitId,
    pub transport: UnitId,
    pub turn: i32,
}

impl StagedSea {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "sea", "save" => self.save.display().to_string(), "capital" => self.capital,
            "near" => self.near, "far" => self.far, "boats" => self.boats, "walker" => self.walker,
            "held" => Json::Arr(self.held.iter().map(|s| Json::from(s.0 as i64)).collect()),
            "yours" => self.yours.0 as i64, "contested" => self.contested.0 as i64,
            "patrol" => self.patrol, "rival" => self.rival, "enemy" => self.enemy, "transport" => self.transport,
            "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedSea`] into `dir` (a game directory).
pub fn sea(dir: &Path) -> Result<StagedSea, String> {
    use ffh_core::ids::PlotIdx;
    let d = ffh_data::global();
    let trireme = d.t::<UnitType>("UNIT_TRIREME");
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    for seed in [4, 1, 2, 3, 5, 6, 7, 8, 9, 10] {
        let mut s = duel_at(dir, seed, 1)?;
        let h = s.human;
        let g = &mut s.g;
        let capital = *g.players[h].cities.first().ok_or("no city")?;
        if !g.city_is_coastal(capital, d.defines.min_water_size_for_ocean) {
            continue;
        }
        let team = g.players[h].team;
        g.team_set_has_tech(team, d.t("TECH_SAILING"), true, Some(h), false, false);
        let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
        for q in g.map.plot_ids() {
            let (x, y) = g.map.xy(q);
            if g.plot_distance(x, y, cx, cy) <= 16 {
                g.plot_set_revealed(q, team, true, false, None, false);
            }
        }
        let range = g.team_sea_range(team);
        // The water next to the capital; the water just out of range nearest the capital; water
        // at 2 from a port; land next to the water 2 or 3 plots from the capital.
        let (mut near, mut far, mut boats, mut walker): (Option<(i32, PlotIdx)>, Option<(i32, PlotIdx)>, Option<(i32, PlotIdx)>, Option<(i32, PlotIdx)>) = (None, None, None, None);
        for q in g.map.plot_ids() {
            let (x, y) = g.map.xy(q);
            let dist = g.plot_distance(x, y, cx, cy);
            if !g.map.plots[q].units.is_empty() || g.map.plots[q].plot_city.is_some() || g.plot_is_impassable(q) {
                continue;
            }
            let key = (dist, q);
            let better = |b: Option<(i32, PlotIdx)>| b.is_none_or(|b| key < b);
            if g.plot_is_water(q) {
                match g.plot_sea_range(team, q) {
                    Some(1) if better(near) => near = Some(key),
                    Some(r) if r == range + 2 && better(far) => far = Some(key),
                    Some(2) if better(boats) => boats = Some(key),
                    _ => {}
                }
            } else if (2..=3).contains(&dist) && g.plot_is_adjacent_to_water(q) && better(walker) {
                walker = Some(key);
            }
        }
        let (Some((_, nq)), Some((_, fq)), Some((_, bq)), Some((_, wq))) = (near, far, boats, walker) else { continue };
        let ((nx, ny), (fx, fy), (bx, by), (wx, wy)) = (g.map.xy(nq), g.map.xy(fq), g.map.xy(bq), g.map.xy(wq));
        let near = g.player_init_unit(h, trireme, nx, ny, None, None);
        let far = g.player_init_unit(h, trireme, fx, fy, None, None);
        g.units[far].sea_turns = 14;
        let boats = g.player_init_unit(h, warrior, bx, by, None, None);
        if !g.unit_is_in_boats(boats) {
            return Err(format!("seed {seed}: the warrior at ({bx}, {by}) is not in boats"));
        }
        let walker = g.player_init_unit(h, warrior, wx, wy, None, None);
        let Some(p2) = sea_phase2(g, h, capital) else { continue };
        let paths = s.save("sea").map_err(|e| format!("save: {e:?}"))?;
        let (held, yours, contested, patrol, rival, enemy, transport) = p2;
        return Ok(StagedSea { save: paths.save, capital, near, far, boats, walker, held, yours, contested, patrol, rival, enemy, transport, turn: s.g.game_turn() });
    }
    Err("no seed with a coastal capital, water out of range and two other seas near it".into())
}

/// The named seas of [`StagedSea`] (phase 2), or None when the map does not allow them: `(held,
/// yours, contested, patrol, rival, enemy, transport)`.
#[allow(clippy::type_complexity)]
fn sea_phase2(g: &mut ffh_core::game::Game, h: PlayerId, capital: ffh_core::ids::CityId) -> Option<(Vec<ffh_core::ids::SeaId>, ffh_core::ids::SeaId, ffh_core::ids::SeaId, UnitId, UnitId, UnitId, UnitId)> {
    use ffh_core::ids::{PlotIdx, SeaId};
    let d = ffh_data::global();
    let trireme = d.t::<UnitType>("UNIT_TRIREME");
    let galleon = d.t::<UnitType>("UNIT_GALLEON");
    let team = g.players[h].team;
    let them = g.player_ids().find(|&p| p != h && g.players[p].alive && !g.player_is_barbarian(p))?;
    let their_team = g.players[them].team;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let held = g.city_seas(capital);
    if held.is_empty() {
        return None;
    }
    let free = |g: &ffh_core::game::Game, q: PlotIdx| g.plot_is_water(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none() && !g.plot_is_impassable(q) && g.map.plots[q].revealed[team];
    // Each sea of the capital: a free plot of it next to the capital.
    let mut held_at = Vec::new();
    for &s in &held {
        let q = g.map.seas[s.idx()].plots.iter().copied().find(|&q| {
            let (x, y) = g.map.xy(q);
            g.plot_distance(x, y, cx, cy) == 1 && free(g, q)
        })?;
        held_at.push(q);
    }
    // The other seas, nearest first (by their nearest revealed plot), with a free plot that has a
    // free neighbour of the same sea not next to an enemy patrol.
    let mut others: Vec<(i32, SeaId, PlotIdx, PlotIdx)> = Vec::new();
    for s in g.sea_ids() {
        if held.contains(&s) {
            continue;
        }
        let mut best: Option<(i32, PlotIdx, PlotIdx)> = None;
        for &q in &g.map.seas[s.idx()].plots {
            let (x, y) = g.map.xy(q);
            let dist = g.plot_distance(x, y, cx, cy);
            if dist > 12 || !free(g, q) || held_at.iter().any(|&e| { let (ex, ey) = g.map.xy(e); g.plot_distance(x, y, ex, ey) <= 2 }) {
                continue;
            }
            let pair = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|&(dx, dy)| dx != 0 || dy != 0).filter_map(|(dx, dy)| g.map.plot_xy(x + dx, y + dy)).find(|&n| g.plot_sea(n) == Some(s) && free(g, n));
            if let Some(n) = pair {
                if best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, q, n));
                }
            }
        }
        if let Some((dist, q, n)) = best {
            others.push((dist, s, q, n));
        }
    }
    others.sort();
    let [(_, yours, yq, ytwin), (_, contested, cq, cn), ..] = others[..] else { return None };
    g.team_declare_war(team, their_team, false, None);
    let place = |g: &mut ffh_core::game::Game, p: PlayerId, ty: UnitType, q: PlotIdx, patrol: bool| {
        let (x, y) = g.map.xy(q);
        let u = g.player_init_unit(p, ty, x, y, None, None);
        if patrol {
            g.unit_plunder(u);
        }
        u
    };
    for &q in &held_at {
        place(g, them, trireme, q, true);
        place(g, them, trireme, q, true);
    }
    let patrol = place(g, h, trireme, yq, true);
    let transport = place(g, h, galleon, ytwin, false);
    let rival = place(g, h, trireme, cq, true);
    let enemy = place(g, them, trireme, cn, true);
    g.seas_refresh_all();
    // What the stage promises.
    let ok = matches!(g.city_harbour(capital), ffh_core::seas::Harbour::Blockaded(_))
        && g.sea_lane(team, g.unit_plot(transport)).is_some_and(|l| l.is_cut())
        && g.sea_state_known(contested, team).control != ffh_core::seas::SeaControl::HeldByUs;
    ok.then_some((held, yours, contested, patrol, rival, enemy, transport))
}

/// Two saved games at a human control point for outposts (docs/NAVAL.md, sections 9 and 10): an
/// outpost of the human's on the coast of another landmass within 14 plots of its coastal capital
/// (founded by the rules, the plots within 16 of the capital revealed), its lane open (`save`); the
/// same with the other player at war and a Frigate of its on Patrol in a sea the lane crosses, the
/// lane cut and counted for 2 turns (`save_cut`).
pub struct StagedOutpost {
    pub save: PathBuf,
    pub save_cut: PathBuf,
    pub outpost: ffh_core::ids::CityId,
    pub turn: i32,
}

impl StagedOutpost {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "outpost", "save" => self.save.display().to_string(), "save_cut" => self.save_cut.display().to_string(),
            "outpost" => self.outpost, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedOutpost`] into `dir` (a game directory).
pub fn outpost(dir: &Path) -> Result<StagedOutpost, String> {
    let d = ffh_data::global();
    let frigate = d.t::<UnitType>("UNIT_FRIGATE");
    for seed in [4, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
        let mut s = duel_at(dir, seed, 1)?;
        let h = s.human;
        let g = &mut s.g;
        let capital = *g.players[h].cities.first().ok_or("no city")?;
        if !g.city_is_coastal(capital, d.defines.min_water_size_for_ocean) {
            continue;
        }
        let team = g.players[h].team;
        let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
        for q in g.map.plot_ids() {
            let (x, y) = g.map.xy(q);
            if g.plot_distance(x, y, cx, cy) <= 16 {
                g.plot_set_revealed(q, team, true, false, None, false);
            }
        }
        let mut sites: Vec<(i32, ffh_core::ids::PlotIdx)> = g
            .map
            .plot_ids()
            .filter(|&q| {
                let (x, y) = g.map.xy(q);
                g.plot_distance(x, y, cx, cy) <= 14 && g.player_can_found_outpost(h, x, y, false)
            })
            .map(|q| {
                let (x, y) = g.map.xy(q);
                (g.plot_distance(x, y, cx, cy), q)
            })
            .collect();
        sites.sort();
        let Some(&(_, site)) = sites.first() else { continue };
        let (sx, sy) = g.map.xy(site);
        let Some(c) = g.player_found_outpost(h, sx, sy) else { continue };
        let Some(lane) = g.outpost_lane(c).filter(|l| !l.is_cut()) else { continue };
        let paths = s.save("outpost").map_err(|e| format!("save: {e:?}"))?;
        // The cut: war, and a Frigate of the other player on Patrol on the lane's middle plot.
        let g = &mut s.g;
        let other = g.player_ids().find(|&q| q != h && !g.player_is_barbarian(q)).ok_or("no rival")?;
        let ot = g.players[other].team;
        g.team_meet(team, ot, false);
        g.team_declare_war(ot, team, false, None);
        let mid = lane.path[lane.path.len() / 2];
        if g.map.plots[mid].sea.is_none() {
            continue;
        }
        let (mx, my) = g.map.xy(mid);
        let f = g.player_init_unit(other, frigate, mx, my, None, None);
        if !g.unit_can_plunder(f, mid, false) || !g.unit_plunder(f) {
            continue;
        }
        g.player_update_lanes(h);
        g.player_update_lanes(h);
        if !g.outpost_lane(c).is_some_and(|l| l.is_cut()) {
            continue;
        }
        let cut = s.save("outpost_cut").map_err(|e| format!("save: {e:?}"))?;
        return Ok(StagedOutpost { save: paths.save, save_cut: cut.save, outpost: c, turn: s.g.game_turn() });
    }
    Err("no seed with an outpost site in reach of a coastal capital".into())
}

/// A saved game (a duel, the human the Illians) at a human control point with Sea Ice (the
/// Illians' Frozen Passage, `ffh_core::ffh::world_ritual_spells::illians`): a patch cast near the
/// coastal capital where it touches the land on two sides, a warrior of the human standing on it
/// (`walker`), a trireme of the human on the water next to it (`ship`, Break ice offered), and a
/// charge of Frozen Passage held (the top bar's world action).
pub struct StagedIce {
    pub save: PathBuf,
    pub capital: ffh_core::ids::CityId,
    /// The plot the patch was cast at.
    pub target: (i32, i32),
    pub walker: UnitId,
    pub ship: UnitId,
    pub turn: i32,
}

impl StagedIce {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "stage" => "ice", "save" => self.save.display().to_string(), "capital" => self.capital,
            "target" => crate::jarr![self.target.0, self.target.1], "walker" => self.walker, "ship" => self.ship, "turn" => self.turn,
        }
    }
}

/// Writes a [`StagedIce`] into `dir` (a game directory).
pub fn ice(dir: &Path) -> Result<StagedIce, String> {
    use ffh_core::ffh::world_ritual_spells::illians as fp;
    use ffh_core::ids::PlotIdx;
    use ffh_core::structs::SpellTarget;
    let d = ffh_data::global();
    let trireme = d.t::<UnitType>("UNIT_TRIREME");
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let spell = d.t::<SpellType>("SPELL_FROZEN_PASSAGE");
    for seed in [4, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
        let mut s = duel_as(dir, seed, 1, Some("CIVILIZATION_ILLIANS"))?;
        let h = s.human;
        let g = &mut s.g;
        let capital = *g.players[h].cities.first().ok_or("no city")?;
        if !g.city_is_coastal(capital, d.defines.min_water_size_for_ocean) {
            continue;
        }
        let team = g.players[h].team;
        let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
        for q in g.map.plot_ids() {
            let (x, y) = g.map.xy(q);
            if g.plot_distance(x, y, cx, cy) <= 12 {
                g.plot_set_revealed(q, team, true, false, None, false);
            }
        }
        if g.player_grant_world_ritual_pending(h).is_none() {
            return Err("the Illians have no world ritual".into());
        }
        let caster = g.player_init_unit(h, warrior, cx, cy, None, None);
        // The target: a patch that touches land on two sides (its shore plots at least 4 apart),
        // with open water next to it for the ship; the nearest to the capital (by plot distance,
        // then plot), 3 plots away or more.
        let mut best: Option<(i32, PlotIdx)> = None;
        for t in g.unit_spell_targets(caster, spell) {
            let SpellTarget::Plot(t) = t else { continue };
            let (tx, ty) = g.map.xy(t);
            let dist = g.plot_distance(tx, ty, cx, cy);
            // Away from a map edge that does not wrap (the camera stops there).
            let edge = |v: i32, n: i32, wraps: bool| wraps || (v >= 7 && v < n - 7);
            if dist < 3 || !edge(tx, g.map.grid_width, g.map.wrap_x) || !edge(ty, g.map.grid_height, g.map.wrap_y) {
                continue;
            }
            let patch = fp::frozen_passage_plots(g, t);
            let shore: Vec<(i32, i32)> =
                patch.iter().flat_map(|&q| fp::plots_within(g, q, 1)).filter(|&q| !g.plot_is_water(q) && !patch.contains(&q)).map(|q| g.map.xy(q)).collect();
            let spread = shore.iter().flat_map(|&(ax, ay)| shore.iter().map(move |&(bx, by)| (ax, ay, bx, by))).map(|(ax, ay, bx, by)| g.plot_distance(ax, ay, bx, by)).max().unwrap_or(0);
            let open = patch.iter().flat_map(|&q| fp::plots_within(g, q, 1)).any(|q| g.plot_is_water(q) && !patch.contains(&q));
            if spread >= 4 && open && best.is_none_or(|b| (dist, t) < b) {
                best = Some((dist, t));
            }
        }
        let Some((_, target)) = best else { continue };
        g.unit_cast_at(caster, spell, SpellTarget::Plot(target));
        if !g.map.plots[target].sea_ice {
            return Err(format!("seed {seed}: Frozen Passage did not freeze its target"));
        }
        g.unit_kill(caster, false, None);
        g.player_grant_world_ritual_pending(h);
        // The walker on the target; the ship on the water next to the patch, by a free ice plot.
        let (tx, ty) = g.map.xy(target);
        let walker = g.player_init_unit(h, warrior, tx, ty, None, None);
        let ship_at = g.map.plot_ids().filter(|&q| g.plot_is_water(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].revealed[team]).find(|&q| {
            fp::plots_within(g, q, 1).into_iter().any(|i| g.map.plots[i].sea_ice && g.map.plots[i].units.is_empty()) && fp::plots_within(g, q, 3).contains(&target)
        });
        let Some(ship_at) = ship_at else { continue };
        let (sx, sy) = g.map.xy(ship_at);
        let ship = g.player_init_unit(h, trireme, sx, sy, None, None);
        let paths = s.save("ice").map_err(|e| format!("save: {e:?}"))?;
        return Ok(StagedIce { save: paths.save, capital, target: (tx, ty), walker, ship, turn: s.g.game_turn() });
    }
    Err("no seed with a coastal capital and a strait or bay to freeze".into())
}

/// A real random specialty offer at the capital's Developing culture threshold.
pub fn specialties(dir: &Path) -> Result<Json, String> {
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let c = *s.g.players[s.human].cities.first().ok_or("no capital")?;
    s.g.cities[c].specialty = None;
    s.g.city_set_culture(c, s.human, 100, true, true);
    s.g.city_offer_specialty(c);
    let paths = s.save("specialties").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "specialties", "save" => paths.save.display().to_string(), "city" => c })
}

/// The capital able to build three early wonders, with their resources in each state: Wheat
/// connected, Cow in the borders, the rest neither.
pub fn wonder_resources(dir: &Path) -> Result<Json, String> {
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let c = *g.players[h].cities.first().ok_or("no capital")?;
    for t in ["TECH_AGRICULTURE", "TECH_CRAFTING", "TECH_ANCIENT_CHANTS"] {
        g.team_set_has_tech(g.players[h].team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    let centre = g.city_plot(c);
    let ours: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| q != centre && g.map.plots[q].owner == Some(h)).collect();
    for &q in &ours {
        g.plot_set_bonus_type(q, None);
    }
    let field = ours.iter().copied().find(|&q| !g.plot_is_water(q)).ok_or("no land")?;
    g.plot_set_bonus_type(field, Some(d.t::<BonusType>("BONUS_COW")));
    g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_WHEAT"), 1);
    let paths = s.save("wonder-resources").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "wonder-resources", "save" => paths.save.display().to_string(), "city" => c })
}

/// The city-perk review fixture: typed mana, double growth and wonders, all legal offers.
pub fn specialties_details(dir: &Path) -> Result<Json, String> {
    use ffh_core::city::specialties::{MANA, DOUBLE_GROWTH, WONDERS};
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let c = *s.g.players[s.human].cities.first().ok_or("no capital")?;
    s.g.cities[c].specialty = None;
    s.g.city_set_culture(c, s.human, 100, true, true);
    let manas = s.g.city_specialty_manas();
    let mana = manas[s.g.soren_rand_num(manas.len() as i32, "City perk review mana") as usize];
    s.g.cities[c].specialty_options = vec![(MANA, None, Some(mana)), (DOUBLE_GROWTH, None, None), (WONDERS, None, None)];
    let paths = s.save("specialties-details").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "specialties-details", "save" => paths.save.display().to_string(), "city" => c })
}

/// `guards` (docs/SIEGES.md): a duel (seed 11, turn 4) where the human's capital stands with its
/// five Town Guards and a second human city (`city`, 4 to 6 plots away, no enemy near) has Walls:
/// five Wall Guards, one of them damaged (`damaged`, at 40% HP), then one removed, so that its
/// squad is 4 of 5 and its muster shows. Every city has a build and a research is chosen, so that
/// no prompt opens.
pub fn guards(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_at(dir, 11, 4)?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let area = g.map.plots[g.city_plot(capital)].area;
    let (x, y) = g
        .map
        .plot_ids()
        .map(|q| g.map.xy(q))
        .filter(|&(x, y)| (4..=6).contains(&g.plot_distance(x, y, cx, cy)))
        .filter(|&(x, y)| g.map.plot_xy(x, y).is_some_and(|q| g.map.plots[q].area == area && g.map.plots[q].units.is_empty()) && g.player_can_found(h, x, y, false))
        .min_by_key(|&(x, y)| (g.plot_distance(x, y, cx, cy), x, y))
        .ok_or("no city site 4 to 6 plots from the capital")?;
    let city = g.player_init_city(h, x, y, true, true);
    g.city_set_num_real_building(city, d.t::<BuildingType>("BUILDING_WALLS"), 1);
    g.city_sync_guard_type(city);
    let guards = g.city_guard_units(city);
    if guards.len() != g.city_guard_cap(city) as usize || guards.iter().any(|&u| g.units[u].unit_type != d.t::<UnitType>("UNIT_WALL_GUARD")) {
        return Err(format!("the walled city's guards: {guards:?}"));
    }
    let damaged = guards[1];
    g.units[damaged].damage = 60;
    g.unit_remove_quietly(guards[guards.len() - 1]);
    g.player_army_sync(h);
    g.player_squad_sync(h);
    // Keep unrelated research and build prompts out of the scene.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for c in g.players[h].cities.clone() {
        if !g.city_is_production(c) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(c, u, false, false, false, false)) {
                g.city_push_order(c, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let turn = g.game_turn();
    let paths = s.save("guards").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "guards", "save" => paths.save.display().to_string(), "turn" => turn, "capital" => capital, "cx" => cx, "cy" => cy, "city" => city, "x" => x, "y" => y, "damaged" => damaged, "guards" => g_ids(&guards[..guards.len() - 1]) })
}

/// A True Wonder stronghold (docs/CARDS.md, section 1; `KEYWORD_STRONGHOLD`): a saved game at a
/// human control point (turn 4 of a duel as the Clan of Embers, seed 11, at peace with the
/// barbarians) where a barbarian city (`city`, at `x`, `y`, 3 to 5 plots from the capital) holds a
/// tier-II True Wonder, garrisoned by two barbarian Warriors, and Rantine (`rantine`) stands in it,
/// ready, able to cast Convert City (`spell`). `kind`: `stronghold` (the first tier-II True
/// Wonder without a wonder building: it allows a unit, a spell or a civic) or
/// `stronghold-building` (one that is a World Wonder building, which stands in the city:
/// `deck::wonder_building`; `building` in the result).
pub fn stronghold(dir: &Path, kind: &str) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_CLAN_OF_EMBERS"))?;
    let h = s.human;
    let g = &mut s.g;
    let barbarian = g.barbarian_player();
    let (ht, bt) = (g.players[h].team, g.players[barbarian].team);
    if g.teams[ht].at_war[bt] {
        g.team_make_peace(ht, bt, true);
    }
    if g.teams[ht].at_war[bt] {
        return Err("no peace with the barbarians".into());
    }
    let capital = *g.players[h].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let area = g.map.plots[g.city_plot(capital)].area;
    let (x, y) = g
        .map
        .plot_ids()
        .map(|q| g.map.xy(q))
        .filter(|&(x, y)| (3..=5).contains(&g.plot_distance(x, y, cx, cy)))
        .filter(|&(x, y)| g.map.plot_xy(x, y).is_some_and(|q| g.map.plots[q].area == area && g.map.plots[q].units.is_empty()) && g.player_can_found(h, x, y, false))
        .min_by_key(|&(x, y)| (g.plot_distance(x, y, cx, cy), x, y))
        .ok_or("no city site 3 to 5 plots from the capital")?;
    let city = g.player_init_city(barbarian, x, y, true, true);
    // A tier-II True Wonder no other city holds: with its World Wonder building, or without any.
    let held: Vec<TechType> = g.cities.iter().filter_map(|(_, c)| c.wonder).collect();
    let with_building = kind == "stronghold-building";
    let world = |t: TechType| {
        ffh_core::deck::wonder_building(d, t)
            .filter(|&b| d.buildings[b].building_class_type.is_some_and(|c| d.building_classes[c].max_global_instances == 1))
    };
    let wonder = d
        .techs
        .keys()
        .filter(|&t| ffh_core::deck::is_true_wonder(d, t) && ffh_core::deck::wonder_band(d, t) == 2 && !held.contains(&t))
        .find(|&t| if with_building { world(t).is_some() } else { ffh_core::deck::wonder_building(d, t).is_none() })
        .ok_or("no tier-II True Wonder free")?;
    g.cities[city].wonder = Some(wonder);
    // The Wonder's building stands in its stronghold, as map generation places it.
    let building = world(wonder).filter(|_| with_building);
    if let Some(b) = building {
        g.city_set_num_real_building(city, b, 1);
    }
    g.city_set_population(city, 3);
    for _ in 0..2 {
        g.player_init_unit(barbarian, d.t::<UnitType>("UNIT_WARRIOR"), x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    }
    let rantine = g.player_init_unit(h, d.t::<UnitType>("UNIT_RANTINE"), x, y, None, None);
    let plot = g.unit_plot(rantine);
    g.plot_set_revealed(plot, ht, true, false, None, false);
    let spell = d.t::<SpellType>("SPELL_CONVERT_CITY_RANTINE");
    if !g.unit_can_cast(rantine, spell, false) {
        let ratings: Vec<(String, i32)> = g.map.plots[plot].units.iter().map(|&u| (d.units[g.units[u].unit_type].base.type_.clone(), g.unit_rating(u))).collect();
        return Err(format!("Rantine cannot cast Convert City in the stronghold: {ratings:?}"));
    }
    g.player_army_sync(h);
    g.player_squad_sync(h);
    // Keep unrelated research and build prompts out of the scene.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for c in g.players[h].cities.clone() {
        if !g.city_is_production(c) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(c, u, false, false, false, false)) {
                g.city_push_order(c, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let turn = g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "turn" => turn, "capital" => capital, "city" => city, "x" => x, "y" => y, "rantine" => rantine, "spell" => Json::idx(spell), "wonder" => Json::idx(wonder), "building" => building.map_or(Json::Null, Json::idx) })
}

/// Unit ids as a JSON array.
fn g_ids(units: &[UnitId]) -> Json {
    Json::Arr(units.iter().map(|&u| Json::from(u)).collect())
}

/// A constructed investment at a human control point. Its counter is advanced by the real rules.
pub fn siege(dir: &Path, kind: &str) -> Result<Json, String> {
    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let rival = s.g.player_ids().find(|&p| p != h && !s.g.player_is_barbarian(p) && s.g.players[p].alive).ok_or("no rival")?;
    let attacker = kind == "siege-attacker";
    let (owner, enemy) = if attacker { (rival, h) } else { (h, rival) };
    let c = *s.g.players[owner].cities.first().ok_or("no city")?;
    let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
    let plots: Vec<_> = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| s.g.plot_xy(cx, cy, dx, dy)).collect();
    // (The city keeps its guards: docs/SIEGES.md.)
    let remove: Vec<_> = plots.iter().flat_map(|&q| s.g.map.plots[q].units.clone()).filter(|&u| !s.g.unit_is_city_guard(u)).collect();
    for u in remove { if s.g.units.contains(u) { s.g.unit_kill(u, false, None); } }
    let grass = s.g.d.t("TERRAIN_GRASS");
    for q in plots {
        s.g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        s.g.plot_set_terrain_type(q, grass, false);
        s.g.plot_set_feature_type(q, None);
    }
    s.g.map_recalculate_areas();
    s.g.update_plot_groups();
    let (ot, et) = (s.g.players[owner].team, s.g.players[enemy].team);
    s.g.team_meet(ot, et, false);
    s.g.team_declare_war(ot, et, false, None);
    // A Palisade: its guards become Palisade Guards before the siege starts.
    if let Some(wall) = s.g.d.ty("BUILDING_PALISADE") { s.g.city_set_num_real_building(c, wall, 1); }
    s.g.city_sync_guard_type(c);
    // `siege-hunger` (the screenshots' besieged city): one guard fallen, one hurt, so that the
    // squad's pips and its stopped muster show.
    if kind == "siege-hunger" {
        let guards = s.g.city_guard_units(c);
        if let [first, .., last] = guards[..] {
            s.g.units[first].damage = 50;
            s.g.unit_remove_quietly(last);
        }
    }
    s.g.player_army_sync(owner);
    s.g.player_squad_sync(owner);
    let warrior = s.g.d.t("UNIT_WARRIOR");
    let mut defenders = Vec::new();
    for _ in 0..2 { defenders.push(s.g.player_init_unit(owner, warrior, cx, cy, None, None)); }
    // The human defending: its defenders are an army, held in the city (docs/SIEGES.md).
    let army = if attacker { None } else { Some(s.g.army_form(owner, &defenders)?) };
    let at = (0..DirectionType::NUM).filter_map(|i| s.g.plot_direction(cx, cy, DirectionType::from_usize(i))).find(|&q| !s.g.plot_is_water(q) && s.g.map.plots[q].plot_city.is_none()).ok_or("no investing plot")?;
    let (x, y) = s.g.map.xy(at);
    let besiegers: Vec<_> = (0..3).map(|_| s.g.player_init_unit(enemy, warrior, x, y, None, None)).collect();
    let n = if kind == "siege-hunger" { 1 } else { 3 };
    for _ in 0..n { s.g.player_update_city_sieges(owner); s.g.player_siege_starve_units(owner); }
    if kind == "siege-relief" {
        s.g.unit_kill(besiegers[0], false, None);
        s.g.player_update_city_sieges(owner);
        s.g.player_siege_starve_units(owner);
    }
    let away = (0..DirectionType::NUM).filter_map(|i| s.g.plot_direction(x, y, DirectionType::from_usize(i))).find(|&q| !s.g.plot_is_water(q) && s.g.map.plots[q].units.is_empty() && s.g.plot_distance(cx, cy, s.g.map.xy(q).0, s.g.map.xy(q).1) > 1).ok_or("no withdrawal plot")?;
    let (ax, ay) = s.g.map.xy(away);
    // Keep unrelated research/build prompts out of the siege walkthrough.
    if let Some(t) = s.g.d.techs.keys().find(|&t| s.g.player_can_research(h, t)) {
        s.g.player_push_research(h, t, true);
    }
    for city in s.g.players[h].cities.clone() {
        if !s.g.city_is_production(city) {
            if let Some(u) = s.g.d.units.keys().find(|&u| s.g.city_can_train(city, u, false, false, false, false)) {
                s.g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "city" => c,
        "unit" => if attacker { besiegers[0] } else { defenders[0] },
        "withdraw" => crate::jarr![ax, ay], "defenders" => defenders, "besiegers" => besiegers, "army" => army, "turn" => s.g.game_turn() })
}

/// A saved game at a human control point (turn 4 of a duel as the Bannor, seed 11) with the dead
/// the rules remember (ffh_core::unit::fallen): Donal Lugh died this turn and recovers, a Champion
/// and an Axeman died and are within Resurrection's reach; in the capital stand a hero with two
/// Wounds (`wounded`) and an Adept with Life III (`caster`), who can cast Resurrection.
pub fn heroes(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let unit = |g: &mut ffh_core::game::Game, name: &str| g.player_init_unit(h, d.t::<UnitType>(name), cx, cy, None, None);
    let promote = |g: &mut ffh_core::game::Game, u: UnitId, names: &[&str]| {
        for n in names {
            g.unit_set_has_promotion(u, d.t::<PromotionType>(n), true);
        }
    };
    let kill = |g: &mut ffh_core::game::Game, u: UnitId| {
        let max = g.d.defines.max_hit_points;
        g.unit_set_damage(u, max, None);
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
    };
    let donal = unit(g, "UNIT_DONAL");
    promote(g, donal, &["PROMOTION_COMBAT1", "PROMOTION_COMBAT2"]);
    g.unit_set_level(donal, 5);
    g.unit_set_experience(donal, 26, -1);
    kill(g, donal);
    let champion = unit(g, "UNIT_CHAMPION");
    promote(g, champion, &["PROMOTION_COMBAT1", "PROMOTION_SHOCK"]);
    g.unit_set_level(champion, 3);
    g.unit_set_experience(champion, 10, -1);
    kill(g, champion);
    let axeman = unit(g, "UNIT_AXEMAN");
    kill(g, axeman);
    if g.players[h].recovering.len() != 1 || g.players[h].fallen.len() != 2 {
        return Err("the staged dead are not remembered".into());
    }
    let wounded = unit(g, "UNIT_SPHENER");
    promote(g, wounded, &["PROMOTION_COMBAT1", "PROMOTION_COMBAT2", "PROMOTION_COMBAT3"]);
    g.unit_set_level(wounded, 6);
    g.unit_set_experience(wounded, 37, -1);
    g.unit_set_wounds(wounded, 2);
    g.unit_set_damage(wounded, 40, None);
    let caster = unit(g, "UNIT_ADEPT");
    promote(g, caster, &["PROMOTION_LIFE1", "PROMOTION_LIFE2", "PROMOTION_LIFE3"]);
    let paths = s.save("heroes").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "heroes", "save" => paths.save.display().to_string(), "capital" => capital, "wounded" => wounded, "caster" => caster, "x" => cx, "y" => cy })
}

/// Auras (docs/PORTING.md, "Spells without micromanagement"): a saved game at a human control
/// point (turn 4 of a duel as the Bannor, seed 11) where an Adept with Body I, Spirit I and
/// Enchantment I (`caster`) stands in the capital with two Axemen (`axeman` the first), its auras
/// (Haste, Courage) given to them; Enchanted Blade is Wonder's only.
pub fn auras(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let caster = g.player_init_unit(h, d.t::<UnitType>("UNIT_ADEPT"), cx, cy, None, None);
    for n in ["PROMOTION_CHANNELING1", "PROMOTION_BODY1", "PROMOTION_SPIRIT1", "PROMOTION_ENCHANTMENT1"] {
        g.unit_set_has_promotion(caster, d.t::<PromotionType>(n), true);
    }
    let axeman = g.player_init_unit(h, d.t::<UnitType>("UNIT_AXEMAN"), cx, cy, None, None);
    g.player_init_unit(h, d.t::<UnitType>("UNIT_AXEMAN"), cx, cy, None, None);
    g.player_sync_auras(h);
    if !g.units[axeman].has_promotion[d.t::<PromotionType>("PROMOTION_HASTED")] {
        return Err("the staged aura gave nothing".into());
    }
    let paths = s.save("auras").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "auras", "save" => paths.save.display().to_string(), "capital" => capital, "caster" => caster, "axeman" => axeman, "x" => cx, "y" => cy })
}

/// Bound summons (docs/ENGAGEMENTS.md, "Summons"): a duel (seed 11, turn 4) with an Archmage of
/// Fire and Air (its strongest summon, the Fire Elemental, bound by default) and two Axemen on
/// open flat land (no feature) within two tiles of the human's capital, one army.
pub fn summons(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let open = |g: &ffh_core::game::Game, x: i32, y: i32| {
        g.map.plot_xy(x, y).is_some_and(|p| !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].plot_city.is_none() && g.map.plots[p].units.is_empty() && g.map.plots[p].feature_type.is_none() && !g.plot_is_hills(p))
    };
    let (x, y) = (-2..=2)
        .flat_map(|dy| (-2..=2).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| (dx, dy) != (0, 0))
        .map(|(dx, dy)| (cx + dx, cy + dy))
        .find(|&(x, y)| open(g, x, y))
        .ok_or("no open plot near the capital")?;
    let caster = g.player_init_unit(h, d.t::<UnitType>("UNIT_ARCHMAGE"), x, y, None, None);
    for n in ["PROMOTION_FIRE1", "PROMOTION_FIRE2", "PROMOTION_FIRE3", "PROMOTION_AIR1", "PROMOTION_AIR2", "PROMOTION_AIR3"] {
        g.unit_set_has_promotion(caster, d.t::<PromotionType>(n), true);
    }
    let a1 = g.player_init_unit(h, d.t::<UnitType>("UNIT_AXEMAN"), x, y, None, None);
    let a2 = g.player_init_unit(h, d.t::<UnitType>("UNIT_AXEMAN"), x, y, None, None);
    // (Research set: no tech choice over the map.)
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    g.army_form(h, &[caster, a1, a2]).map_err(|e| format!("army: {e}"))?;
    g.player_army_sync(h);
    if g.unit_bound_summon(caster).is_none() {
        return Err("the staged caster has no summon".into());
    }
    let paths = s.save("summons").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "summons", "save" => paths.save.display().to_string(), "caster" => caster, "axeman" => a1, "x" => x, "y" => y })
}

/// Vassals (docs/VASSALS.md, section 4): a duel (seed 11, turn 4) where the human holds five
/// cities (its capital and four more on the best free sites), for the Form a Dominion picker.
pub fn vassals(dir: &Path) -> Result<Json, String> {
    use ffh_core::ffh::cards::world;

    let mut s = duel_with(dir, 11, 4, None, &[])?;
    let human = s.human;
    let g = &mut s.g;
    while g.players[human].cities.len() < 5 {
        let taken: Vec<_> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
        let land: Vec<_> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none_or(|p| p == human)).collect();
        let site = world::best_sites(g, &land, 1, None, &taken).first().copied().ok_or("no site for the vassals stage")?;
        let (x, y) = g.map.xy(site);
        g.player_init_city(human, x, y, true, true);
    }
    // Keep unrelated research/build prompts out of the walkthrough.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(human, t)) {
        g.player_push_research(human, t, true);
    }
    for city in g.players[human].cities.clone() {
        if !g.city_is_production(city) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(city, u, false, false, false, false)) {
                g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let cities = g.players[human].cities.clone();
    let capital = g.player_get_capital_city(human);
    let paths = s.save("vassals").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "vassals", "save" => paths.save.display().to_string(), "cities" => cities, "capital" => capital })
}

/// Vassals control (docs/VASSALS.md, section 6): the human master with two cities and three
/// vassals showing all three readiness states (Ready/Steady with Assault waypoint and flowing
/// spare resources + map-node mana; Unready/Mobilize with 0% tribute; Overweight/Economy trimming
/// excess units), plus a rival civilization holding a vassal of its own (for the diplomatic blob
/// readout in Foreign Affairs and map city waypoint pins).
pub fn vassals_control(dir: &Path) -> Result<Json, String> {
    use ffh_core::ids::{CityId, PlotIdx};
    use ffh_core::vassals::{VassalMandate, VassalWaypoint};
    use ffh_data::*;

    let mut s = game_with(dir, 41, 4, 3, "WORLDSIZE_SMALL", None, &[GameOptionType::GAMEOPTION_NO_BARBARIANS])?;
    let human = s.human;
    let ht = s.g.players[human].team;
    let d = s.g.d;

    // Ensure every starting player has at least one city.
    for p in s.g.civ_player_ids().collect::<Vec<_>>() {
        if s.g.players[p].cities.is_empty() {
            if let Some(u) = s.g.players[p].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found) {
                let (x, y) = (s.g.units[u].x, s.g.units[u].y);
                s.g.player_init_city(p, x, y, true, true);
            }
        }
    }

    // Give human a second city so "Give city…" has a transferable city.
    let found_extra_city = |g: &mut ffh_core::game::Game, p: PlayerId| -> Option<CityId> {
        let plots: Vec<PlotIdx> = g.map.plot_ids().collect();
        for q in plots {
            let (x, y) = g.map.xy(q);
            let clear = g.cities.iter().all(|(_, c)| g.plot_distance(c.x, c.y, x, y) >= 4);
            if clear && g.player_can_found(p, x, y, false) {
                return Some(g.player_init_city(p, x, y, true, true));
            }
        }
        None
    };
    found_extra_city(&mut s.g, human);

    // Meet all civs.
    let others: Vec<PlayerId> = s.g.civ_player_ids().filter(|&p| p != human).collect();
    for &o in &others {
        let ot = s.g.players[o].team;
        s.g.team_meet(ht, ot, false);
    }
    let (v1, v2, rival) = (others[0], others[1], others[2]);
    // Form a 3rd human vassal from 3 temporary cities, and also give rival a vassal so Foreign Affairs shows the blob.
    let mut h_temp = Vec::new();
    for _ in 0..3 {
        if let Some(c) = found_extra_city(&mut s.g, human) {
            h_temp.push(c);
        }
    }
    let v3 = s.g.player_form_vassal(human, &h_temp).ok_or("failed to form v3")?;

    let mut r_temp = Vec::new();
    for _ in 0..3 {
        if let Some(c) = found_extra_city(&mut s.g, rival) {
            r_temp.push(c);
        }
    }
    let rival_vassal = s.g.player_form_vassal(rival, &r_temp).ok_or("failed to form rival vassal")?;
    let rvt = s.g.players[rival_vassal].team;
    s.g.team_meet(ht, rvt, false);

    // Make v1 and v2 vassals of human too.
    for v in [v1, v2] {
        let vt = s.g.players[v].team;
        s.g.team_assign_vassal(ht, vt, false);
        // Give each vassal a second city so targets look substantial.
        found_extra_city(&mut s.g, v);
    }

    // Declare war on rival so Assault waypoint is active and meaningful.
    let rt = s.g.players[rival].team;
    s.g.team_declare_war(ht, rt, false, None);
    let rival_city = s.g.players[rival].cities[0];
    let human_cap = s.g.player_get_capital_city(human).unwrap();

    // Give human a land army so Support waypoint option is available.
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let (hx, hy) = (s.g.cities[human_cap].x, s.g.cities[human_cap].y);
    let hu = s.g.player_init_unit(human, warrior, hx, hy, None, None);
    let _ = s.g.army_form(human, &[hu]);

    // Clear existing vassal units so readiness states are deterministic and clean.
    for v in [v1, v2, v3] {
        for u in s.g.players[v].units.clone() {
            if s.g.units.contains(u) {
                s.g.unit_kill(u, false, None);
            }
        }
    }

    // Vassal 1: Steady (10% tribute), Ready, main army of v1_target units, Assault waypoint on rival_city,
    // flowing spare Wheat + spare map-node mana.
    let v1_cap = s.g.player_get_capital_city(v1).unwrap();
    let (v1x, v1y) = (s.g.cities[v1_cap].x, s.g.cities[v1_cap].y);
    let v1_target = s.g.player_vassal_field_target(v1).max(4);
    // Add 1 garrison unit + v1_target field soldiers in an army outside/at capital.
    s.g.player_init_unit(v1, warrior, v1x, v1y, None, None);
    let mut v1_units = Vec::new();
    for _ in 0..v1_target {
        v1_units.push(s.g.player_init_unit(v1, warrior, v1x, v1y, None, None));
    }
    let _ = s.g.army_form(v1, &v1_units);
    s.g.player_set_vassal_mandate(human, v1, VassalMandate::Steady).unwrap();
    s.g.player_set_vassal_waypoint(human, v1, VassalWaypoint::Assault(rival_city)).unwrap();

    // Hook up spare Wheat and spare non-palace mana on v1's capital tiles so they flow automatically.
    let wheat = d.t::<BonusType>("BONUS_WHEAT");
    let node_mana = d
        .bonuses
        .keys()
        .find(|&b| s.g.bonus_is_mana(b) && s.g.player_palace_mana_bonuses(v1, b) == 0 && s.g.player_get_num_available_bonuses(human, b) == 0)
        .unwrap();
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    let node_imp = d.improvements.keys().find(|&i| d.improvements[i].improvement_bonus[node_mana].bonus_trade).unwrap();
    let road = d.t::<RouteType>("ROUTE_ROAD");
    for tech in d.techs.keys() {
        s.g.team_set_has_tech(s.g.players[v1].team, tech, true, Some(v1), false, false);
    }
    for (dx, dy, bonus, imp) in [(1, 0, wheat, farm), (-1, 0, wheat, farm), (0, 1, node_mana, node_imp), (0, -1, node_mana, node_imp)] {
        if let Some(q) = s.g.map.plot_xy(v1x + dx, v1y + dy) {
            s.g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
            s.g.plot_set_owner(q, Some(v1), false, false);
            s.g.plot_set_bonus_type(q, Some(bonus));
            s.g.plot_set_improvement_type(q, Some(imp));
            s.g.plot_set_route_type(q, Some(road), false);
        }
    }

    // Vassal 2: Mobilize (0% tribute), Unready (0 field soldiers), Defend human capital, Raids active.
    s.g.player_set_vassal_mandate(human, v2, VassalMandate::Mobilize).unwrap();
    s.g.player_set_vassal_raid_offense(human, v2, true).unwrap();
    s.g.player_set_vassal_waypoint(human, v2, VassalWaypoint::Defend(human_cap)).unwrap();

    // Vassal 3: Economy (10% tribute), Overweight (excess field soldiers to trim), Conquest: Hold home.
    let v3_cap = s.g.player_get_capital_city(v3).unwrap();
    let (v3x, v3y) = (s.g.cities[v3_cap].x, s.g.cities[v3_cap].y);
    for _ in 0..12 {
        s.g.player_init_unit(v3, warrior, v3x, v3y, None, None);
    }
    s.g.player_set_vassal_mandate(human, v3, VassalMandate::Economy).unwrap();
    s.g.player_set_vassal_war_offense(human, v3, false).unwrap();

    // Give vassals realistic non-zero commerce rates so tribute figures read cleanly.
    s.g.players[v1].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 1800;
    s.g.players[v1].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 2600;
    s.g.players[v2].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 1400;
    s.g.players[v2].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 2100;
    s.g.players[v3].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 1600;
    s.g.players[v3].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 2400;
    s.g.players[human].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 60;
    s.g.players[human].commerce_percent[CommerceType::COMMERCE_GOLD.idx()] = 40;

    // Reveal around every city so rival cities appear in waypoints and can be inspected on the map
    // without forcing HD-2D SwiftShader to build terrain chunks for the entire globe.
    for c in s.g.cities.ids() {
        let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
        for dy in -3..=3 {
            for dx in -3..=3 {
                if let Some(q) = s.g.map.plot_xy(cx + dx, cy + dy) {
                    s.g.plot_set_revealed(q, ht, true, false, None, false);
                }
            }
        }
    }

    s.g.update_plot_groups();

    // Keep unrelated prompts out of the walkthrough.
    if let Some(t) = d.techs.keys().find(|&t| s.g.player_can_research(human, t)) {
        s.g.player_push_research(human, t, true);
    }
    for city in s.g.players[human].cities.clone() {
        if !s.g.city_is_production(city) {
            if let Some(u) = d.units.keys().find(|&u| s.g.city_can_train(city, u, false, false, false, false)) {
                s.g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }

    let (rx, ry) = (s.g.cities[rival_city].x, s.g.cities[rival_city].y);
    let paths = s.save("vassals-control").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! {
        "stage" => "vassals-control",
        "save" => paths.save.display().to_string(),
        "rival_city" => rival_city,
        "rival_x" => rx,
        "rival_y" => ry,
        "vassals" => vec![v1, v2, v3],
        "rival_vassal" => rival_vassal,
    })
}

/// Raids (docs/RAIDS.md, section 8): a duel (seed 11, turn 4) at war, the land within 2 of a city
/// cleared to grassland (two hills with mines and cottages on its first ring, size 5, so the take
/// is worth reading), a three-Axeman army on a cottage of its countryside next to it.
/// - `raid-order`: the city is the rival's, the army the human's: it can take the Raid order.
/// - `raid-order-doviello`: the same with the Doviello, whose raids give research too.
/// - `raid-overrun`: the city is the human's (no guard), the army the rival's, holding the Raid
///   order; the human's raid step has run: the city is overrun, the take made.
/// - `raid-haunted`: as `raid-overrun`, the raiders Hidden: haunted.
/// - `raid-contested`: as `raid-overrun`, the city's posture Always and its guard one Warrior at
///   10% HP: it sallies and does not drive the raiders off, so the city is contested.
pub fn raid(dir: &Path, kind: &str) -> Result<Json, String> {
    use ffh_core::army::Station;
    use ffh_core::raid::{RaidState, Sally};
    let mut s = duel_as(dir, 11, 4, (kind == "raid-order-doviello").then_some("CIVILIZATION_DOVIELLO"))?;
    let h = s.human;
    let rival = s.g.player_ids().find(|&p| p != h && !s.g.player_is_barbarian(p) && s.g.players[p].alive).ok_or("no rival")?;
    let (owner, raider) = if kind.starts_with("raid-order") { (rival, h) } else { (h, rival) };
    let g = &mut s.g;
    let c = *g.players[owner].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let plots: Vec<_> = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(cx, cy, dx, dy)).collect();
    let remove: Vec<_> = plots.iter().flat_map(|&q| g.map.plots[q].units.clone()).collect();
    for u in remove {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let grass = g.d.t("TERRAIN_GRASS");
    for &q in &plots {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
        g.plot_set_feature_type(q, None);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    // The first ring: the city's own, two hills with mines, cottages on the rest.
    let (mine, cottage) = (g.d.t::<ImprovementType>("IMPROVEMENT_MINE"), g.d.t::<ImprovementType>("IMPROVEMENT_COTTAGE"));
    let ring: Vec<_> = (0..DirectionType::NUM).filter_map(|i| g.plot_direction(cx, cy, DirectionType::from_usize(i))).collect();
    for (i, &q) in ring.iter().enumerate() {
        g.plot_set_owner(q, Some(owner), false, false);
        if i == 1 || i == 5 {
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
            g.plot_set_improvement_type(q, Some(mine));
        } else {
            g.plot_set_improvement_type(q, Some(cottage));
        }
    }
    for &q in &plots {
        g.plot_update_working_city(q);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g.city_set_population(c, 5);
    g.city_assign_working_plots(c);
    let (ot, rt) = (g.players[owner].team, g.players[raider].team);
    g.team_meet(ot, rt, false);
    g.team_declare_war(ot, rt, false, None);
    // The army on a cottage of the countryside (fields), next to the city.
    let at = ring.iter().copied().find(|&q| g.map.plots[q].improvement_type == Some(cottage) && g.plot_in_countryside(q, c)).ok_or("no countryside plot")?;
    let (x, y) = g.map.xy(at);
    let axeman = g.d.t::<UnitType>("UNIT_AXEMAN");
    let units: Vec<_> = (0..3).map(|_| g.player_init_unit(raider, axeman, x, y, None, None)).collect();
    let army = g.army_form(raider, &units).map_err(|e| format!("army: {e}"))?;
    let mut guard = Vec::new();
    match kind {
        "raid-order" | "raid-order-doviello" => {
            if let Some(why) = g.army_raid_refusal(army, c) {
                return Err(format!("the order is refused: {why}"));
            }
        }
        "raid-overrun" | "raid-contested" | "raid-haunted" => {
            if kind == "raid-contested" {
                let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
                let u = g.player_init_unit(h, warrior, cx, cy, None, None);
                g.player_army_sync(h);
                g.units[u].damage = 90;
                guard.push(u);
                g.city_set_sally(h, c, Sally::Always).map_err(|e| format!("posture: {e}"))?;
            }
            if kind == "raid-haunted" {
                let hidden = g.d.t::<PromotionType>("PROMOTION_HIDDEN");
                for &u in &units {
                    g.unit_set_has_promotion(u, hidden, true);
                }
            }
            g.army_set_station(raider, army, Station::Raid(c)).map_err(|e| format!("the order: {e:?}"))?;
            g.player_do_raids(h);
            let want = match kind {
                "raid-overrun" => RaidState::Overrun,
                "raid-haunted" => RaidState::Haunted,
                _ => RaidState::Contested,
            };
            if g.city_raid_state(c) != want {
                return Err(format!("{kind}: the city is {:?}", g.city_raid_state(c)));
            }
        }
        _ => return Err(format!("no stage {kind}")),
    }
    // Keep unrelated research/build prompts out of the walkthrough.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for city in g.players[h].cities.clone() {
        if !g.city_is_production(city) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(city, u, false, false, false, false)) {
                g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let turn = s.g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "turn" => turn, "city" => c, "army" => army, "units" => units, "guard" => guard, "x" => x, "y" => y, "cx" => cx, "cy" => cy })
}

/// `stage inspiration` (docs/PORTING.md, "Inspiration"): a duel (seed 11, turn 4, the Amurites)
/// whose human has drawn its Inspired techs (`inspired`) as a window would draw them, for the top
/// bar's Inspired stat and the tech tree's badges.
pub fn inspiration(dir: &Path) -> Result<Json, String> {
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_AMURITES"))?;
    let h = s.human;
    let g = &mut s.g;
    let drawn = g.player_draw_inspiration(h);
    if drawn.is_empty() {
        return Err("no Inspired tech drawn".into());
    }
    g.players[h].inspired = drawn.clone();
    let paths = s.save("inspiration").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "inspiration", "save" => paths.save.display().to_string(), "inspired" => Json::Arr(drawn.iter().map(|&t| Json::idx(t)).collect()), "turn" => s.g.game_turn() })
}

/// `stage mana` (docs/PORTING.md, "Mana needs no node"): a duel (seed 11, turn 4, the Amurites)
/// where the human knows Elementalism but not Knowledge of the Ether, two plots of its own next to
/// the capital hold Air Mana (`air`: it counts, drawn as the shrine) and Fire Mana (`fire`: it
/// waits for Knowledge of the Ether, drawn as the deposit), with no improvement or route, and a
/// new worker `worker` stands on the Fire Mana: its improvement builds are refused.
pub fn mana(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_AMURITES"))?;
    let h = s.human;
    let g = &mut s.g;
    let team = g.players[h].team;
    for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING", "TECH_ELEMENTALISM"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    let plots: Vec<(i32, i32)> = free_plots_near_capital(g, h)?.into_iter().filter(|&(x, y)| g.map.plot_xy(x, y).is_some_and(|p| g.map.plots[p].owner == Some(h) && g.map.plots[p].bonus_type.is_none())).collect();
    let (&(ax, ay), &(fx, fy)) = (plots.first().ok_or("no free plot")?, plots.get(1).ok_or("no second free plot")?);
    for (x, y, bonus) in [(ax, ay, "BONUS_MANA_AIR"), (fx, fy, "BONUS_MANA_FIRE")] {
        let p = g.map.plot_xy(x, y).ok_or("off the map")?;
        g.plot_set_improvement_type(p, None);
        g.plot_set_route_type(p, None, true);
        g.plot_set_feature_type(p, None);
        g.plot_set_bonus_type(p, Some(d.t::<BonusType>(bonus)));
    }
    let air = g.map.plot_xy(ax, ay).ok_or("off the map")?;
    let fire = g.map.plot_xy(fx, fy).ok_or("off the map")?;
    if g.plot_land_mana(air).is_none() || g.plot_land_mana(fire).is_some() {
        return Err("the staged mana does not count as staged".into());
    }
    let worker = g.player_init_unit(h, d.t::<UnitType>("UNIT_WORKER"), fx, fy, None, None);
    let paths = s.save("mana").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "mana", "save" => paths.save.display().to_string(), "air" => crate::jarr![ax, ay], "fire" => crate::jarr![fx, fy], "worker" => worker, "turn" => s.g.game_turn() })
}

/// `stage winter` (docs/ARMAGEDDON_ENDING.md): a duel (seed 11, turn 4) of the Illians' human, whose
/// capital has completed the Ascension; Armageddon has just begun. `capital` is the human's
/// city (at `at`), where Auric ascended.
pub fn winter(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_ILLIANS"))?;
    let g = &mut s.g;
    let capital = g.players[s.human].capital_city.ok_or("no capital")?;
    g.ev_project_built(capital, d.t::<ProjectType>("PROJECT_ASCENSION"));
    g.global_counter = g.global_counter_limit;
    g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    g.armageddon_do_turn();
    if g.winter_city() != Some(capital) || !g.armageddon_began() {
        return Err("no Endless Winter in Armageddon".into());
    }
    let (x, y) = (g.cities[capital].x, g.cities[capital].y);
    let paths = s.save("winter").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "winter", "save" => paths.save.display().to_string(), "capital" => capital, "at" => crate::jarr![x, y], "turn" => s.g.game_turn() })
}

/// `stage beacon` (docs/ARMAGEDDON_ENDING.md, "Seen coming"): a duel (seed 11, turn 4, the human the
/// Hippus) under way in Armageddon, with 12 turns left on the timer: the rival's capital builds the Tower
/// of Mastery (`rival` at `at`), the human's `capital` the final Altar.
pub fn beacon(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_HIPPUS"))?;
    let h = s.human;
    let g = &mut s.g;
    let capital = g.players[h].capital_city.ok_or("no capital")?;
    let rival = g.civ_player_ids().find(|&p| p != h && g.players[p].alive).and_then(|p| g.players[p].capital_city).ok_or("the rival has no capital")?;
    g.global_counter = g.global_counter_limit;
    g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    g.armageddon_do_turn();
    g.armageddon.timer = g.game_turn() + 12 - g.armageddon.began.ok_or("Armageddon did not begin")?;
    for (c, name, put) in [(rival, "BUILDING_TOWER_OF_MASTERY", 780), (capital, "BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL", 90)] {
        g.city_clear_order_queue(c);
        g.city_push_order(c, OrderType::ORDER_CONSTRUCT, d.t::<BuildingType>(name).i(), -1, false, false, false, true);
        g.city_add_turn_production(c, put * g.city_production_needed(c) / 1200);
        if g.city_ending_ritual(c).is_none() {
            return Err(format!("{name} is not under way"));
        }
    }
    let at = (g.cities[rival].x, g.cities[rival].y);
    let paths = s.save("beacon").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "beacon", "save" => paths.save.display().to_string(), "capital" => capital, "rival" => rival, "at" => crate::jarr![at.0, at.1], "turn" => s.g.game_turn() })
}

/// `stage armageddon` (docs/ARMAGEDDON_ENDING.md): a duel (seed 11, turn 4, the Sheaim: the
/// demonic side, so their cities show Raze city) where the human's capital has the final Altar, as if
/// it had been conquered with it, and a second city beside it, the rival's capital has the Tower
/// of Mastery and Influential culture (the culture lifeboat's floor), and the counter has just reached
/// 100 with every event failed: Armageddon under way, Carcosa risen, the rival's capital locked as the
/// most cultured city. The human knows the techs of the Tower of Mastery
/// and of the four lesser towers, so the capital's production list shows the four: the
/// towers whose mana it has (two of a tower's four spheres, the Tower of Divination three), and
/// the others refused. The Tower of Mastery is not listed: the Sheaim can never build it.
/// `capital` and `second` are the human's cities, `carcosa` Carcosa's tile.
pub fn armageddon(dir: &Path) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = duel_as(dir, 11, 4, Some("CIVILIZATION_SHEAIM"))?;
    let h = s.human;
    let g = &mut s.g;
    let capital = g.players[h].capital_city.ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let team = g.players[h].team;
    for t in ["TECH_ARCANE_LORE", "TECH_ALTERATION", "TECH_DIVINATION", "TECH_NECROMANCY", "TECH_ELEMENTALISM"] {
        g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    let site = g
        .map
        .plot_ids()
        .filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_type != PlotType::PLOT_PEAK && g.map.plots[q].plot_city.is_none())
        .filter(|&q| g.map.plots[q].owner.is_none_or(|o| o == h))
        .map(|q| (g.map.xy(q), q))
        .filter(|&((x, y), _)| (3..=5).contains(&g.plot_distance(cx, cy, x, y)))
        .min_by_key(|&((x, y), q)| (g.plot_distance(cx, cy, x, y), q))
        .ok_or("no site for a second city")?;
    let ((sx, sy), _) = site;
    let second = g.player_init_city(h, sx, sy, true, true);
    let floor = g.culture_threshold(d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL));
    // (The Sheaim cannot build a lifeboat; they can hold one they conquered.)
    let altar = d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL");
    g.city_set_num_real_building(capital, altar, 1);
    g.armageddon_building_built(capital, altar);
    // The rival completed the Tower of Mastery: its capital is a lifeboat site, and the most cultured city.
    let mastery = d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    let rival = g.civ_player_ids().find(|&p| p != h && g.players[p].alive).and_then(|p| g.players[p].capital_city).ok_or("the rival has no capital")?;
    g.city_set_num_real_building(rival, mastery, 1);
    g.armageddon_building_built(rival, mastery);
    let owner = g.cities[rival].owner;
    g.city_set_culture(rival, owner, floor, true, true);
    g.global_counter = g.global_counter_limit;
    g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    g.armageddon_do_turn();
    if !g.armageddon_began() {
        return Err("Armageddon did not begin".into());
    }
    let carcosa = g.armageddon.lifeboats.iter().find(|l| l.kind == ffh_core::armageddon::LifeboatKind::Carcosa).map(|l| g.map.xy(l.plot)).ok_or("Carcosa did not rise")?;
    if !g.city_is_lifeboat(capital) || g.armageddon.lifeboats.len() != 4 {
        return Err("not the four lifeboats: Carcosa, the Tower's, the Altar's, and the most cultured city".into());
    }
    let paths = s.save("armageddon").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "armageddon", "save" => paths.save.display().to_string(), "capital" => capital, "second" => second, "carcosa" => crate::jarr![carcosa.0, carcosa.1], "turn" => s.g.game_turn() })
}
