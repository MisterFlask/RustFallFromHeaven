//! The attack preview (spec section 2; the plan screen): what the player sees before an attack.
//! Pure (`&self`): it plays the battle many times on a private RNG and never touches the game's.
//!
//! **The plan** ([`Game::engage_preview`]): the attacker's pool on the plot it attacks from, its
//! slots and lanes, the formation (the one given, checked, or the rules' auto formation), the auto
//! formation itself and the pool's units not in the formation; the defenders the attacker's team
//! sees and their formation (the rules' auto formation of them, as the real fight forms them),
//! the ground and its rules.
//!
//! **The forecast**: `ENGAGEMENT_PREVIEW_RUNS` battles of the real fight's own code on that
//! set-up ([`Game::engage_setup`]): the morale check and the opening's defensive strikes as pure
//! rolls ([`Game::engage_morale_rolls`], [`Game::engage_opening_rolls`]), then the formation
//! resolver, all on an [`Rng`] seeded from the plan (both formations, the plots, the turn), so
//! the same plan always shows the same numbers. A move that declares war previews the battle after
//! the declaration: the opening's strikes test war as that fight does. It gives each side's
//! expected units fallen and escaped, the chance the defender's line is wiped out, the chance the
//! attacker wins (the defenders lose: [`super::engage::engage_verdict`]) and the
//! chance the plot falls (the defenders lost, their line wiped out with no defender left on the
//! plot: none in reserve, none that sat out), the chance the attacker's line is wiped out, and per
//! committed fighter its chance to fall and to escape.
//!
//! **Frozen** ([`Game::engage_forecast_frozen`]): when a human attacker's attack whose battle gets
//! a log is made, its plan is recomputed (the same seed: the numbers it saw) into the log
//! (`report::FrozenForecast`).

use super::arrange::Place;
use super::engage::{damage_from_hp, hp_from_damage, BattleEffect, Setup};
use super::formation::{self, FighterIdx, Fate, Ground, GroundRule, Side};
use super::pick::WarTest;
use super::report::{ForecastFighter, FrozenForecast};
use super::slots::Slots;
use super::stats::HitCtx;
use super::summons::{Called, CalledUnit, SummonCall};
use ffh_data::{SpellType, UnitType};
use crate::game::Game;
use std::cell::RefCell;
use std::rc::Rc;
use crate::ids::*;
use crate::rng::Rng;
use crate::unit::{Declared, UnitOverlay};

/// What a preview is of.
#[derive(Copy, Clone, Debug)]
pub struct PreviewInput {
    pub player: PlayerId,
    pub from: PlotIdx,
    pub to: PlotIdx,
    /// The attacking squad (`None`: the strongest, as the real fight picks it; `squads.rs`).
    pub squad: Option<SquadId>,
    /// The war the attack assumes ([`WarTest::DeclareWar`] for a move that declares it).
    pub war: WarTest,
}

impl PreviewInput {
    /// `player`'s attack from `from` on `to` at war, with its strongest squad.
    pub fn new(player: PlayerId, from: PlotIdx, to: PlotIdx) -> PreviewInput {
        PreviewInput { player, from, to, squad: None, war: WarTest::AtWar }
    }
}

/// An attacking squad a preview offers (docs/ENGAGEMENTS.md, "Squads").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSquad {
    /// The squad (`None`: units in no squad, formed for the battle).
    pub squad: Option<SquadId>,
    pub body: crate::army::SquadBody,
    /// Its number within its body (1-based; 0 for units in no squad).
    pub number: u32,
    /// Its units that can attack, in their cells.
    pub places: Vec<Place>,
}

/// A fighter of the forecast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewFighter {
    pub unit: UnitId,
    pub side: Side,
    /// The chance it falls, and escapes (percent).
    pub fall_pct: i32,
    pub escape_pct: i32,
}

/// The sampled forecast of a plan (the battles of the real resolver on the preview's RNG).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub runs: i32,
    /// The chance (per mille) the defender's line is wiped out, the plot falls, and the
    /// attacker's line is wiped out.
    pub wiped_permille: i32,
    pub falls_permille: i32,
    pub repulsed_permille: i32,
    /// The chance (per mille) the attacker wins: the defenders lose ([`super::engage::engage_verdict`];
    /// the last battle's, for [`Game::engage_forecast_waves`]).
    pub won_permille: i32,
    /// Expected units fallen and escaped per side (attacker, defender), x100.
    pub lost_x100: [i32; 2],
    pub escaped_x100: [i32; 2],
    /// Each committed fighter, in the engagement's order (the attacker's formation by lane then
    /// row, then the defender's).
    pub per: Vec<PreviewFighter>,
}

/// One battle as the prediction ledger scores an attack ([`Game::engage_forecast_if_verdicts`]),
/// in per mille.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttackVerdicts {
    pub runs: i32,
    /// The attacking side takes or clears the plot; it is repulsed (its line wiped out, the
    /// defender's not).
    pub won_permille: i32,
    pub repulsed_permille: i32,
    /// Each committed attacker (not the summons): the chance its side takes or clears the plot
    /// and it does not fall, and the chance it falls or its side is repulsed.
    pub per: Vec<(UnitId, i32, i32)>,
}

/// The attack preview (module comment).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngagePreview {
    pub slots: Slots,
    /// Lanes per side (attacker, defender).
    pub lanes: [u8; 2],
    /// The defended plot's ground and its rules that apply.
    pub ground: Ground,
    pub rules: Vec<GroundRule>,
    /// The attacker's pool, the plan's formation, the rules' auto formation of the pool, and the
    /// pool's units not in the plan's formation.
    pub pool: Vec<UnitId>,
    pub formation: Vec<Place>,
    pub auto: Vec<Place>,
    pub reserve: Vec<UnitId>,
    /// The attacker's squads that can attack (`squads.rs`), and which of them fights (an index;
    /// the order's, else the strongest).
    pub squads: Vec<PreviewSquad>,
    pub squad: usize,
    /// The defenders' squad that fights (`None`: units in no squad), and its number in its body.
    pub def_squad: Option<SquadId>,
    pub def_squad_number: u32,
    /// The defender's candidates the attacker's team sees, their formation, and those not in it.
    pub defenders: Vec<UnitId>,
    pub def_formation: Vec<Place>,
    pub def_reserve: Vec<UnitId>,
    /// The summons the battle calls, each side's (summons.rs); not in `forecast.per`.
    pub summons: Vec<PreviewSummon>,
    pub forecast: Forecast,
    /// The team an attack would declare war on.
    pub declare_war: Option<TeamId>,
    /// The committed units (either side) starving in an invested city (docs/SIEGES.md), each
    /// with the percent change of the damage it deals (`STARVATION_DAMAGE_DEALT_PERCENT`); the
    /// forecast counts it.
    pub starving: Vec<(UnitId, i32)>,
    /// The ships that fire into the battle from the coast before round 1, each side's
    /// (docs/NAVAL.md, 4.7); the forecast counts their shots.
    pub shore: Vec<super::shore::ShoreShip>,
    /// On a city: which battle of the attacking squad's assault this attack would be, and the
    /// most an assault fights (`ENGAGEMENT_ASSAULT_BATTLES`; assault.rs); `None` elsewhere.
    pub assault: Option<(i32, i32)>,
    /// The attack is an ambush (ambush.rs): two of the defenders swap places in each battle of
    /// the forecast, `def_formation` being where they stand before it.
    pub ambush: bool,
    /// The city's guards that desert as the attack begins (council.rs), in no other list here.
    pub deserters: i32,
}

/// What the attacker knows of the defense: the defender's candidates, the units on the plot its
/// opening reads (strikers), and the war its opening assumes (a declare-war plan's: once declared;
/// `None`: the wars now).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DefView {
    pub candidates: Vec<UnitId>,
    pub on_plot: Vec<UnitId>,
    pub declared: Option<Declared>,
}

/// A fighter's fate in one sampled battle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum SampleFate {
    /// Not on the field (sat out, or a unit a kill may create that none did).
    Off,
    Standing,
    Fell,
    Withdrew,
}

/// One sampled battle (`Game::engage_sample_battle`), by set-up index.
struct SampledBattle {
    fate: Vec<SampleFate>,
    end_hp: Vec<i32>,
    sat: Vec<bool>,
    down: [bool; 2],
    /// The side that lost ([`super::engage::engage_verdict`]).
    loser: Option<Side>,
}

/// FNV-1a over the words: the preview RNG's seed.
fn seed_of(words: &[u32]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for w in words {
        for b in w.to_le_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    h
}

/// The preview's set-up: the pool, the plan's formation (as given, else the auto formation), the
/// auto formation, the defender's formation, the view of the defense and the battle's set-up;
/// with summons (summons.rs), the copy of the game they were made in, whose set-up it is.
struct Plan {
    /// The defending squad's number within its body (0: units in no squad).
    def_number: u32,
    squads: Vec<PreviewSquad>,
    squad: usize,
    pool: Vec<UnitId>,
    formation: Vec<Place>,
    auto: Vec<Place>,
    def_formation: Vec<Place>,
    view: DefView,
    setup: Setup,
    scratch: Option<Rc<Game>>,
    summons: Vec<SummonCall>,
}

/// The copies of the game a forecast of several battles made its battles' summons in
/// ([`Game::engage_plan_finish`]), by the summons called: a memo within one forecast, or shared by
/// the forecasts of one pass over the same game ([`ForecastCopies`]). A copy is the whole game
/// ([`Game::scratch_copy`]), the most of what a battle plan with summons costs, and the battles of
/// one forecast (the same squads against the defenders left, a wave after another) mostly call the
/// same summons, whose copy is then the same: the same game, the same units made in it. At most
/// `keep` copies are kept (the least recently used dropped first); a plan holds its own.
struct SummonCopies {
    keep: usize,
    kept: Vec<(Vec<SummonCall>, Rc<Game>, Vec<CalledUnit>)>,
    /// Copies made, and found in the memo.
    made: i64,
    found: i64,
}

impl SummonCopies {
    fn new(keep: usize) -> RefCell<SummonCopies> {
        RefCell::new(SummonCopies { keep, kept: Vec::new(), made: 0, found: 0 })
    }
}

/// The copies of the game that the battle plans of several forecasts of one game make their
/// summons in, shared ([`Game::engage_forecast_waves_staged`]): the forecasts of a pass over the
/// game that does not change it (the AI's estimate of each of its cities, `ffh_ai::oracle`) call
/// the same summons again and again (the city's casters against each stack in reach, the stack's
/// against the garrison as it stands and reinforced), and a copy made for the same summons of the
/// same game is the same copy. It borrows the game, so the game cannot change while it lives; a
/// forecast of another game is refused (a panic). At most [`FORECAST_SHARED_COPIES`] are kept.
/// Sharing changes no forecast: only which copies are made again.
pub struct ForecastCopies<'g> {
    game: &'g Game,
    memo: RefCell<SummonCopies>,
}

impl<'g> ForecastCopies<'g> {
    pub fn new(game: &'g Game) -> ForecastCopies<'g> {
        ForecastCopies { game, memo: SummonCopies::new(FORECAST_SHARED_COPIES) }
    }

    /// The copies made, and found again (a forecast's own memo counts too).
    pub fn counts(&self) -> (i64, i64) {
        let m = self.memo.borrow();
        (m.made, m.found)
    }
}

/// A summon of a plan (summons.rs): who calls it, its unit type, side and cell, its HP and max
/// HP (centi-HP and HP) and A against nobody (x100), and its chance to fall (percent). It is made
/// for the battle, so it has no unit in the game yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSummon {
    /// Its caster (a unit a kill may create: its creator, or the caster of the summon that is).
    pub caster: UnitId,
    /// The summon's spell; `None`: a unit a kill may create, off the field until one does.
    pub spell: Option<SpellType>,
    pub unit_type: UnitType,
    pub side: Side,
    pub lane: u8,
    pub row: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub a: i32,
    pub fall_pct: i32,
}

impl Forecast {
    /// This forecast frozen for a battle log, each fighter named by its log index (`index_of`).
    pub(crate) fn frozen(&self, index_of: impl Fn(UnitId) -> Option<FighterIdx>) -> FrozenForecast {
        FrozenForecast {
            runs: self.runs,
            wiped_permille: self.wiped_permille,
            falls_permille: self.falls_permille,
            repulsed_permille: self.repulsed_permille,
            won_permille: self.won_permille,
            lost_x100: self.lost_x100,
            per: self.per.iter().filter_map(|x| Some(ForecastFighter { b: index_of(x.unit)?, fall_pct: x.fall_pct, escape_pct: x.escape_pct })).collect(),
        }
    }
}

impl Game {
    /// The attack preview of `inp` (module comment). `Err`: the reason the attack is refused, as
    /// the real fight gives it (an invalid formation, no unit that can attack, nobody there), or
    /// the plot is not visible to the attacker's team.
    pub fn engage_preview(&self, inp: &PreviewInput) -> Result<EngagePreview, &'static str> {
        let plan = self.engage_preview_plan(inp)?;
        let runs = self.d.defines.engagement_preview_runs.max(1);
        let g = plan.scratch.as_deref().unwrap_or(self);
        let mut forecast = g.engage_forecast_sampled(&plan.setup, &plan.view, runs);
        let s = &plan.setup;
        // The summons, which have no unit in this game, apart from the units.
        let summons: Vec<PreviewSummon> = (0..s.units.len())
            .filter(|&i| g.units[s.units[i]].battle_summon)
            .filter_map(|i| {
                let u = s.units[i];
                let call = plan.summons.iter().find(|c| c.side == s.sides[i] && (c.lane, c.row) == s.places[i])?;
                let f = &s.fighters[i];
                let fall_pct = forecast.per.iter().find(|x| x.unit == u).map_or(0, |x| x.fall_pct);
                let spell = match call.what {
                    Called::Summon(sp) => Some(sp),
                    Called::OnKill(_) => None,
                };
                Some(PreviewSummon { caster: call.caster, spell, unit_type: call.unit_type, side: call.side, lane: call.lane, row: call.row, hp: f.hp, max_hp: f.max_hp, a: f.a, fall_pct })
            })
            .collect();
        forecast.per.retain(|x| !g.units[x.unit].battle_summon);
        let formation = plan.formation.clone();
        let reserve = plan.pool.iter().copied().filter(|u| !formation.iter().any(|p| p.unit == *u)).collect();
        let declare_war = match inp.war {
            WarTest::DeclareWar(t) => Some(t),
            WarTest::AtWar => None,
        };
        Ok(EngagePreview {
            slots: s.slots.clone(),
            lanes: s.lanes,
            ground: s.ground,
            rules: s.ground.rules(&s.params),
            pool: plan.pool.clone(),
            squads: plan.squads.clone(),
            squad: plan.squad,
            def_squad: s.squads[Side::Defender.index()],
            def_squad_number: plan.def_number,
            formation,
            auto: plan.auto.clone(),
            reserve,
            defenders: plan.view.candidates.clone(),
            def_formation: plan.def_formation.clone(),
            def_reserve: s.def_reserve(),
            summons,
            forecast,
            declare_war,
            starving: g.engage_dealt_mods(s),
            shore: s.shore.clone(),
            ambush: plan.setup.ambush,
            deserters: self.engage_deserters(inp.to, inp.player, inp.war).len() as i32,
            assault: self.engage_assault_battle(&plan.formation.iter().map(|q| q.unit).collect::<Vec<_>>(), inp.to).map(|n| (n, self.engage_assault_battles())),
        })
    }

    /// What `p`'s team knows of the defense of `to` against `force` (module comment): the
    /// defender's candidates (as the real fight finds them: invisible units are never
    /// candidates), the units on the plot it can see and the war `war` assumes.
    pub(crate) fn engage_def_view(&self, p: PlayerId, to: PlotIdx, force: &[UnitId], war: WarTest) -> DefView {
        let team = self.players[p].team;
        let candidates = self.engage_defenders(to, p, force, war);
        let deserters = self.engage_deserters(to, p, war);
        let on_plot = self.map.plots[to].units.iter().copied().filter(|u| !deserters.contains(u)).filter(|&u| !self.unit_is_invisible(u, team, true)).collect();
        DefView { candidates, on_plot, declared: self.engage_declaration(team, war) }
    }

    fn engage_preview_plan(&self, inp: &PreviewInput) -> Result<Plan, &'static str> {
        self.engage_preview_plan_with(inp, None)
    }

    /// [`Game::engage_preview_plan`]; `places`: the attacker's formation as the real fight
    /// committed it (a frozen forecast), in place of the input's squad.
    fn engage_preview_plan_with(&self, inp: &PreviewInput, places: Option<&[Place]>) -> Result<Plan, &'static str> {
        let (p, from, to) = (inp.player, inp.from, inp.to);
        // docs/RAIDS.md, section 13: a raid attacks no city.
        if self.plot_raid_war_city(to, self.players[p].team).is_some() {
            return Err(crate::raid_war::RAID_NO_CITY);
        }
        let ctx = HitCtx::new(from, to);
        let pool = self.engage_attackers(p, from, to, inp.war);
        let field = self.engage_attacking_squads(from, &pool, &ctx);
        let squads: Vec<PreviewSquad> = field.iter().map(|f| PreviewSquad { squad: f.squad, body: f.body, number: f.number, places: f.places.clone() }).collect();
        let strongest = self.engage_strongest_squad(&field, Side::Attacker, &ctx);
        let auto = strongest.map_or_else(Vec::new, |i| field[i].places.clone());
        let squad = match inp.squad {
            Some(s) => field.iter().position(|f| f.squad == Some(s)).ok_or("that squad cannot attack there")?,
            None => strongest.unwrap_or(0),
        };
        let formation = match places {
            Some(f) => f.to_vec(),
            None => field.get(squad).map_or_else(Vec::new, |f| f.places.clone()),
        };
        if formation.is_empty() {
            return Err("no unit can attack there");
        }
        if !self.plot_is_visible(to, self.players[p].team) {
            return Err("you cannot see that plot");
        }
        let force: Vec<UnitId> = formation.iter().map(|q| q.unit).collect();
        let view = self.engage_def_view(p, to, &force, inp.war);
        let slots = self.engage_squad_slots_of(p);
        let mut plan = self.engage_plan_finish(ctx, slots, pool, formation, auto, view, None)?;
        plan.setup.squads[Side::Attacker.index()] = field.get(squad).and_then(|f| f.squad);
        plan.squads = squads;
        plan.squad = squad;
        Ok(plan)
    }

    /// The rest of a plan once the attacker's pool and formation and the view of the defense are
    /// known: the defender's formation, the summons (in a copy of the game) and the battle's
    /// set-up. Shared by the preview and the hypothetical forecast ([`Game::engage_forecast_if`]);
    /// a forecast of several battles passes its `copies` (the copy of the summons it already made).
    fn engage_plan_finish(&self, ctx: HitCtx, slots: Slots, pool: Vec<UnitId>, formation: Vec<Place>, auto: Vec<Place>, view: DefView, copies: Option<&RefCell<SummonCopies>>) -> Result<Plan, &'static str> {
        // The defender's squad against this formation, in its cells (squads.rs).
        let def_plan = self.engage_def_plan(&ctx, slots, &formation, &view.candidates)?;
        let def_formation = def_plan.def.clone();
        let def_number = def_plan.number;
        // The summons (summons.rs) are made for the battle: the plan makes them in a copy of the
        // game, as the real fight will (the same units, the same ids), and is that copy's.
        let summons = self.engage_summon_calls(&ctx, &formation, &def_plan);
        if summons.is_empty() {
            let setup = self.engage_setup_plan(ctx, def_plan, formation.clone(), view.candidates.clone(), &[])?;
            return Ok(Plan { def_number, squads: Vec::new(), squad: 0, pool, formation, auto, def_formation, view, setup, scratch: None, summons });
        }
        // Found: the copy becomes the most recently used.
        let kept = copies.and_then(|c| {
            let mut c = c.borrow_mut();
            let i = c.kept.iter().position(|k| k.0 == summons)?;
            let k = c.kept.remove(i);
            let out = (k.1.clone(), k.2.clone());
            c.kept.push(k);
            c.found += 1;
            Some(out)
        });
        let (scratch, made) = match kept {
            Some(k) => k,
            None => {
                let mut scratch = self.scratch_copy();
                let made = scratch.engage_call_summons(&summons);
                let scratch = Rc::new(scratch);
                if let Some(c) = copies {
                    let mut c = c.borrow_mut();
                    if c.kept.len() >= c.keep.max(1) {
                        c.kept.remove(0);
                    }
                    c.kept.push((summons.clone(), scratch.clone(), made.clone()));
                    c.made += 1;
                }
                (scratch, made)
            }
        };
        let setup = scratch.engage_setup_plan(ctx, def_plan, formation.clone(), view.candidates.clone(), &made)?;
        Ok(Plan { def_number, squads: Vec::new(), squad: 0, pool, formation, auto, def_formation, view, setup, scratch: Some(scratch), summons })
    }

    /// Whether every one of `units` would be pushed back somewhere by a lost battle outside a city
    /// (apply.rs, step 7b), an attack from `from`.
    pub(crate) fn engage_all_pushable(&self, units: &[UnitId], from: Option<PlotIdx>) -> bool {
        units.iter().all(|&u| self.engage_push_plot(&[u], from).is_some())
    }

    /// The seed of a set-up's forecast: both formations (sorted), the plots, the turn.
    fn engage_forecast_seed(&self, setup: &Setup) -> u32 {
        let mut words: Vec<u32> = Vec::with_capacity(3 * setup.units.len() + 6);
        words.push(0x464f_524d); // "FORM"
        for s in [Side::Attacker, Side::Defender] {
            let mut f = setup.formation(s);
            f.sort();
            for p in f {
                words.extend([p.unit.0, p.lane as u32, p.row as u32]);
            }
            words.push(u32::MAX);
        }
        words.push(setup.ctx.from.map_or(u32::MAX, |p| p.0));
        words.push(setup.ctx.to.0);
        words.push(self.game_turn() as u32);
        seed_of(&words)
    }

    /// One battle of `setup` sampled on `rng` (the real fight's morale check, opening and battle):
    /// the opening over the units `view.on_plot`, reading and updating `ov` (the units' damage).
    /// Each fighter's fate (set-up index), HP at the end, who sat out and which lines went down.
    /// `pressed`: an attacker of the formation fought an earlier battle of its assault on the city
    /// in this forecast ([`Game::engage_forecast_assault`]), so the city's buildings do not strike
    /// (assault.rs), as for one that did in the game.
    fn engage_sample_battle(&self, setup: &Setup, view: &DefView, pre: &[BattleEffect], ov: &mut UnitOverlay, rng: &mut Rng, pressed: bool) -> SampledBattle {
        // An ambush: this battle's swap of two defenders (ambush.rs).
        let setup = &*setup.for_battle(rng);
        let n = setup.units.len();
        let n_att = setup.n_att;
        let mut sat = setup.initial_sat_out();
        let hp_now = |ov: &UnitOverlay| -> Vec<i32> { (0..n).map(|i| hp_from_damage(ov.damage(self, setup.units[i]), setup.fighters[i].max_hp)).collect() };
        // The HP when the engagement begins (who lost counts from it).
        let start = hp_now(ov);
        self.engage_morale_rolls(&setup.units, n_att, &mut sat, rng);
        // The units seen on the plot that this game still holds. A plan's scratch copy (a save
        // and load, then the battle's summons) keeps every unit the view read from the game: the
        // summons capture nothing where they are made (`Game::calling_summons`; they once took a
        // settler alone on the plot, and a city: a dangling `CityId` in the copy). Kept as a check.
        let on_plot: Vec<UnitId> = view.on_plot.iter().copied().filter(|&u| self.units.contains(u)).collect();
        self.engage_opening_rolls(&setup.units, n_att, &sat, &on_plot, ov, rng);
        let mut hp = hp_now(ov);
        let mut effects = pre.to_vec();
        effects.extend(self.engage_opening_spells(setup, &hp));
        // Card: Thunderhead Tower (docs/CARDS.md), as the real fight.
        if !pressed {
            self.engage_arms_opening(setup, &sat, &mut hp, None);
        }
        // The ships on the coast (docs/NAVAL.md, 4.7), as the real fight.
        self.engage_shore_fire(setup, &sat, &mut hp, &mut *rng, None);
        let (f, map) = if effects.is_empty() {
            setup.battle(&sat, &hp)
        } else {
            let mut s = setup.clone();
            s.apply_effects(&effects, &mut hp);
            s.battle(&sat, &hp)
        };
        let out = formation::resolve_quiet(&f, &mut *rng);
        let mut fate = vec![SampleFate::Off; n];
        let mut end_hp = hp;
        // Card: an illusion (past the set-up's fighters) is not counted.
        for (k, e) in out.fighters.iter().enumerate().filter(|&(k, _)| map[k] < n) {
            fate[map[k]] = match e.fate {
                Fate::Fell { .. } => SampleFate::Fell,
                Fate::Withdrew { .. } => SampleFate::Withdrew,
                Fate::Standing => SampleFate::Standing,
            };
            end_hp[map[k]] = e.hp;
        }
        // A unit a kill could have created that none did never fought (as the real fight counts).
        let entered: Vec<usize> = out.spawned.iter().filter_map(|sp| sp.unit.map(|u| map[u as usize])).collect();
        let fought = |i: usize| fate[i] != SampleFate::Off && (!setup.is_on_kill(i) || entered.contains(&i));
        let tally = setup.tally(&start, &end_hp, fought, |i| fate[i] == SampleFate::Fell, |i| fate[i] == SampleFate::Withdrew);
        let loser = super::engage::engage_verdict(tally).0;
        SampledBattle { fate, end_hp, sat, down: out.down, loser }
    }

    /// `runs` battles of `setup` (the real fight's morale check, opening and battle) on a private
    /// RNG seeded from the set-up, the opening over the units `view.on_plot` (what the attacker
    /// sees there) at war as `view` has it.
    pub(crate) fn engage_forecast_sampled(&self, setup: &Setup, view: &DefView, runs: i32) -> Forecast {
        let n = setup.units.len();
        let mut rng = Rng::new(self.engage_forecast_seed(setup));
        let pre = self.engage_pre_battle(setup);
        let fresh = UnitOverlay::with_declared(view.declared.as_ref());
        // The plot falls when the defenders lost and none is left: in a city their line wiped out
        // with none in reserve and none that sat out (withdrawn defenders flee); elsewhere the
        // survivors are pushed back, so when each of them has somewhere to go.
        let reserve = !setup.def_reserve().is_empty();
        let pushable = !setup.in_city && self.engage_all_pushable(&setup.candidates, setup.ctx.from);
        let (mut wiped, mut falls, mut repulsed, mut won) = (0i64, 0i64, 0i64, 0i64);
        let mut fell = vec![0i64; n];
        let mut escaped = vec![0i64; n];
        for _ in 0..runs {
            let mut ov = fresh.clone();
            let b = self.engage_sample_battle(setup, view, &pre, &mut ov, &mut rng, false);
            for i in 0..n {
                match b.fate[i] {
                    SampleFate::Fell => fell[i] += 1,
                    SampleFate::Withdrew => escaped[i] += 1,
                    _ => {}
                }
            }
            let defenders_lost = b.loser == Some(Side::Defender);
            if defenders_lost {
                won += 1;
            }
            if b.down[1] {
                wiped += 1;
            }
            let sat_def = setup.of(Side::Defender).any(|i| b.sat[i]);
            let emptied = if setup.in_city { b.down[1] && !reserve && !sat_def } else { b.down[1] && !reserve && !sat_def || pushable };
            if defenders_lost && emptied {
                falls += 1;
            }
            if b.down[0] {
                repulsed += 1;
            }
        }
        let runs64 = runs as i64;
        let per_mille = |k: i64| (k * 1000 / runs64) as i32;
        let side_sum = |v: &[i64], s: Side| -> i32 { (setup.of(s).map(|i| v[i]).sum::<i64>() * 100 / runs64) as i32 };
        Forecast {
            runs,
            wiped_permille: per_mille(wiped),
            falls_permille: per_mille(falls),
            repulsed_permille: per_mille(repulsed),
            won_permille: per_mille(won),
            lost_x100: [side_sum(&fell, Side::Attacker), side_sum(&fell, Side::Defender)],
            escaped_x100: [side_sum(&escaped, Side::Attacker), side_sum(&escaped, Side::Defender)],
            per: (0..n)
                .map(|i| PreviewFighter {
                    unit: setup.units[i],
                    side: setup.sides[i],
                    fall_pct: (fell[i] * 100 / runs64) as i32,
                    escape_pct: (escaped[i] * 100 / runs64) as i32,
                })
                .collect(),
        }
    }

    /// The plan of `p`'s attack from `from` on `to` with `formation`, frozen for its battle log
    /// (module comment): a human attacker's preview; `None` for an AI attacker or when the plan
    /// cannot be made.
    /// Its summons are in `per` with the ids the real fight gives them, when it is made before
    /// them ([`Forecast::frozen`] names them by log index).
    pub(crate) fn engage_forecast_frozen(&self, p: PlayerId, from: PlotIdx, to: PlotIdx, formation: &[Place]) -> Option<Forecast> {
        if !self.players[p].human {
            return None;
        }
        let inp = PreviewInput { player: p, from, to, squad: None, war: WarTest::AtWar };
        let plan = self.engage_preview_plan_with(&inp, Some(formation)).ok()?;
        let runs = self.d.defines.engagement_preview_runs.max(1);
        let g = plan.scratch.as_deref().unwrap_or(self);
        Some(g.engage_forecast_sampled(&plan.setup, &plan.view, runs))
    }

    /// The forecast of a battle that is not on the board yet (the AI's estimator,
    /// docs/CALIBRATION.md, "The battle forecast"): `attackers` (one player's, wherever they
    /// stand now) attacking `target` as if they stood on `from` (a land plot next to `target`: its
    /// approach's slots, river crossing and ground count, as for an attack from there), against
    /// the defenders now on `target` plus `extra_defenders` (units elsewhere now, as if they stood
    /// on `target`), in `runs` battles. Pure and deterministic as the preview: the same set-up,
    /// the same seed (both formations, the plots, the turn), so for a real attack (the attacker's
    /// pool on `from`, no extras) whose strongest squad is the pool's auto formation (one Auto
    /// squad) it is the preview's forecast at the same `runs`. The attackers are taken as one
    /// force in the auto formation (5 places), not by their squads.
    ///
    /// The pool is the attackers that could make the attack: one standing on `from` already as the
    /// real fight picks it ([`Game::unit_can_engage`]: moves and attacks left), any other one if
    /// it is a land unit able to attack (not a missile, not a battle summon) that
    /// could stand on `from` (land, or water it walks on; a peak it can climb) within its combat
    /// limit; its moves are not counted (it is assumed to arrive). The defenders are those the
    /// attack would meet there (the real fight's candidates: invisible units are never one), the
    /// extras tested the same way; an extra defender keeps its own state (damage, fortification).
    ///
    /// `sight`: [`ForecastSight::Attacker`] refuses, as the preview does, a target the
    /// attacker's team does not see (the forecast of an attack must not read a garrison its
    /// planner cannot see); [`ForecastSight::Defender`] does not test it (the defender's own
    /// forecast of an attack on its plot: it knows its garrison). `Err`: the attackers are not
    /// one player's, `from` is not next to `target`, `target` is water, no attacker could attack,
    /// nobody to fight, or (`Attacker`) the target unseen.
    pub fn engage_forecast_if(&self, attackers: &[UnitId], from: PlotIdx, target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn) -> Result<Forecast, &'static str> {
        let plan = self.engage_forecast_if_plan(attackers, from, target, extra_defenders, sight, when)?;
        let g = plan.scratch.as_deref().unwrap_or(self);
        let mut forecast = g.engage_forecast_sampled(&plan.setup, &plan.view, runs.max(1));
        forecast.per.retain(|x| !g.units[x.unit].battle_summon);
        Ok(forecast)
    }

    /// The plan of [`Game::engage_forecast_if`]'s battle (its `Err`s).
    fn engage_forecast_if_plan(&self, attackers: &[UnitId], from: PlotIdx, target: PlotIdx, extra_defenders: &[UnitId], sight: ForecastSight, when: ForecastTurn) -> Result<Plan, &'static str> {
        let p = self.engage_forecast_check(attackers.iter().copied(), &[from], target, sight)?;
        let pool = self.engage_forecast_pool(attackers, from, target, when, WarTest::AtWar);
        let ctx = HitCtx::new(from, target);
        let att_slots = self.engage_squad_slots_of(p);
        let auto = self.engage_auto_formation(&pool, Side::Attacker, &att_slots, &ctx);
        if auto.is_empty() {
            return Err("no unit can attack there");
        }
        let force: Vec<UnitId> = auto.iter().map(|q| q.unit).collect();
        let view = self.engage_forecast_view(p, target, &force, extra_defenders, WarTest::AtWar);
        let slots = self.engage_squad_slots_of(p);
        self.engage_plan_finish(ctx, slots, pool, auto.clone(), auto, view, None)
    }

    /// [`Game::engage_forecast_if`]'s battle as the prediction ledger scores an attack
    /// (`telemetry::Outcome::AttackWon`: a unit's next attack wins when its side takes or clears
    /// the plot and it does not fall, loses when it falls or its side is repulsed, and is void
    /// otherwise): the same plan, seed and runs (the same battles), counted per committed
    /// attacker. `Err`: as `engage_forecast_if`.
    pub fn engage_forecast_if_verdicts(&self, attackers: &[UnitId], from: PlotIdx, target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn) -> Result<AttackVerdicts, &'static str> {
        let plan = self.engage_forecast_if_plan(attackers, from, target, extra_defenders, sight, when)?;
        let g = plan.scratch.as_deref().unwrap_or(self);
        let (setup, view) = (&plan.setup, &plan.view);
        let runs = runs.max(1);
        // As `engage_forecast_sampled`: the same seed, one battle a run on a fresh overlay.
        let mut rng = Rng::new(g.engage_forecast_seed(setup));
        let pre = g.engage_pre_battle(setup);
        let fresh = UnitOverlay::with_declared(view.declared.as_ref());
        let reserve = !setup.def_reserve().is_empty();
        let pushable = !setup.in_city && g.engage_all_pushable(&setup.candidates, setup.ctx.from);
        let att: Vec<usize> = setup.of(Side::Attacker).filter(|&i| !g.units[setup.units[i]].battle_summon && !setup.is_on_kill(i)).collect();
        let (mut won, mut repulsed) = (0i64, 0i64);
        let mut per = vec![(0i64, 0i64); att.len()];
        for _ in 0..runs {
            let mut ov = fresh.clone();
            let b = g.engage_sample_battle(setup, view, &pre, &mut ov, &mut rng, false);
            let defenders_lost = b.loser == Some(Side::Defender);
            let sat_def = setup.of(Side::Defender).any(|i| b.sat[i]);
            let emptied = if setup.in_city { b.down[1] && !reserve && !sat_def } else { b.down[1] && !reserve && !sat_def || pushable };
            // The engagement's result: taken or cleared, else repulsed, else held.
            let side_won = defenders_lost && emptied || b.down[1];
            let side_lost = !side_won && b.down[0];
            won += side_won as i64;
            repulsed += side_lost as i64;
            for (k, &i) in att.iter().enumerate() {
                let fell = b.fate[i] == SampleFate::Fell;
                per[k].0 += (side_won && !fell) as i64;
                per[k].1 += (fell || side_lost) as i64;
            }
        }
        let r = runs as i64;
        let per_mille = |k: i64| (k * 1000 / r) as i32;
        Ok(AttackVerdicts {
            runs,
            won_permille: per_mille(won),
            repulsed_permille: per_mille(repulsed),
            per: att.iter().zip(&per).map(|(&i, &(w, l))| (setup.units[i], per_mille(w), per_mille(l))).collect(),
        })
    }

    /// The forecast of a sally (docs/RAIDS.md, sections 4 and 5.1) of player `p`'s sallying squad
    /// `att` (its units in their cells) from the city's plot `from` against the raiders on `to`,
    /// in `runs` battles: the real sally's set-up ([`HitCtx::sally`], the defending squad and the
    /// summons as the real fight picks and calls them), sampled on a
    /// private RNG seeded from the set-up (no draw of the game's). `Err`: nobody to fight.
    pub(crate) fn engage_sally_forecast(&self, p: PlayerId, from: PlotIdx, to: PlotIdx, att: Vec<Place>, runs: i32) -> Result<Forecast, &'static str> {
        if att.is_empty() {
            return Err("no unit can attack there");
        }
        let ctx = HitCtx::sally(from, to);
        let force: Vec<UnitId> = att.iter().map(|q| q.unit).collect();
        let view = self.engage_def_view(p, to, &force, WarTest::AtWar);
        let slots = self.engage_squad_slots_of(p);
        let plan = self.engage_plan_finish(ctx, slots, force, att.clone(), att, view, None)?;
        let g = plan.scratch.as_deref().unwrap_or(self);
        let mut forecast = g.engage_forecast_sampled(&plan.setup, &plan.view, runs.max(1));
        forecast.per.retain(|x| !g.units[x.unit].battle_summon);
        Ok(forecast)
    }

    /// The checks of a hypothetical forecast (`engage_forecast_if`'s `Err`s): the attacking
    /// player.
    fn engage_forecast_check(&self, mut attackers: impl Iterator<Item = UnitId>, froms: &[PlotIdx], target: PlotIdx, sight: ForecastSight) -> Result<PlayerId, &'static str> {
        let Some(first) = attackers.next() else { return Err("no attackers") };
        if !self.units.contains(first) {
            return Err("an attacker is gone");
        }
        let p = self.units[first].owner;
        for u in attackers {
            if !self.units.contains(u) {
                return Err("an attacker is gone");
            }
            if self.units[u].owner != p {
                return Err("attackers of several players");
            }
        }
        let (tx, ty) = self.map.xy(target);
        for &from in froms {
            let (fx, fy) = self.map.xy(from);
            if self.step_distance(fx, fy, tx, ty) != 1 {
                return Err("the attack does not come from a plot next to the target");
            }
        }
        if self.plot_is_water(target) {
            return Err("no engagement on water");
        }
        if sight == ForecastSight::Attacker && !self.plot_is_visible(target, self.players[p].team) {
            return Err("you cannot see that plot");
        }
        Ok(p)
    }

    /// The pool of a hypothetical attack (`engage_forecast_if`): those of `attackers` on `from` in
    /// the plot's order that can attack (now: as the real fight picks them; on their next turn:
    /// as [`Game::engage_could_attack_from_war`], moves and attacks restored), then the others that
    /// could.
    fn engage_forecast_pool(&self, attackers: &[UnitId], from: PlotIdx, target: PlotIdx, when: ForecastTurn, war: WarTest) -> Vec<UnitId> {
        let can = |u: UnitId| match when {
            ForecastTurn::Now => self.unit_can_engage(u, target, war),
            ForecastTurn::Next => self.engage_could_attack_from_war(u, from, target, war),
        };
        let mut pool: Vec<UnitId> = self.map.plots[from].units.iter().copied().filter(|&u| attackers.contains(&u) && can(u)).collect();
        for &u in attackers {
            if !pool.contains(&u) && self.unit_plot_opt(u) != Some(from) && self.engage_could_attack_from_war(u, from, target, war) {
                pool.push(u);
            }
        }
        pool
    }

    /// The defense a hypothetical attack meets (`engage_forecast_if`): the real fight's view, and
    /// the extra defenders it would meet as if they stood on `target`.
    fn engage_forecast_view(&self, p: PlayerId, target: PlotIdx, force: &[UnitId], extra_defenders: &[UnitId], war: WarTest) -> DefView {
        let team = self.players[p].team;
        let mut view = self.engage_def_view(p, target, force, war);
        let declared = self.engage_declared(team, war);
        for &d in extra_defenders {
            if !self.units.contains(d) || view.candidates.contains(&d) || self.unit_plot_opt(d) == Some(target) {
                continue;
            }
            if self.engage_meets(d, target, team, force, declared.as_ref()) && self.engage_can_defend(d, target) {
                view.candidates.push(d);
                view.on_plot.push(d);
            }
        }
        view
    }

    /// The forecast of the battles that follow one another on `target` in a turn
    /// ([`Game::engage_forecast_if`] for each, the state carried from one to the next): each
    /// entry of `attacks` is units attacking as if from a plot next to `target`; its pool attacks
    /// in its auto formation, then the units of the pool not in it (the reserve, which has not
    /// attacked) in theirs, and so on, every unit once, at most [`FORECAST_MAX_WAVES`] battles in
    /// all; then the next entry. In each run the battles are fought in that order until the plot
    /// falls (a battle the defenders lose with none of them left; one they win leaves the plot
    /// empty, and the next battle, if any, takes it unopposed): the defenders that fell or fled
    /// are gone, the survivors keep their damage (and the
    /// strikers used up stay used up); each battle meets the
    /// defenders left (the defender's formation of them as the rules form it from the game's
    /// state: the damage of earlier battles of the run does not reorder it).
    ///
    /// The result: `falls_permille` the chance the plot falls by the last battle, `wiped_permille`
    /// that it falls or the last battle fought wiped out the defender's line, `repulsed_permille`
    /// that it does not fall and the last battle fought wiped out the attacker's; losses over all
    /// the battles; `per` every unit committed in some run (attackers by battle, then the
    /// defenders). With one battle (a pool that fits one formation)
    /// the battle is `engage_forecast_if`'s, sampled on a seed of its own. `Err`: as
    /// `engage_forecast_if` (for the first battle).
    pub fn engage_forecast_waves(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn) -> Result<Forecast, &'static str> {
        self.engage_forecast_waves_war(attacks, target, extra_defenders, runs, sight, when, WarTest::AtWar)
    }

    /// [`Game::engage_forecast_waves`] under `war`: with [`WarTest::DeclareWar`], the battles as
    /// they would be fought once that war is declared (the AI's estimate of an attack it has not
    /// declared yet: an invasion it weighs before choosing the war).
    pub fn engage_forecast_waves_war(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn, war: WarTest) -> Result<Forecast, &'static str> {
        let mut out = self.engage_forecast_waves_in(attacks, target, extra_defenders, &[runs], sight, when, war, None, &|_| false)?;
        Ok(out.pop().expect("one forecast for one stage"))
    }

    /// [`Game::engage_forecast_waves_war`] played in stages, as
    /// [`Game::engage_forecast_assault_staged`]: the forecast after `stages[0]` runs and, while
    /// `go_on` says so of the last one, after `stages[1]` runs, and so on. A stage's forecast is the
    /// one a call with its runs returns (the runs do not change the forecast's seed, so a shorter
    /// forecast is the first runs of a longer one); the battle plans, most of the cost, are made
    /// once for all the stages, and the runs of an earlier stage are not played again. `copies`:
    /// the copies of the game its plans make their summons in, shared with the other forecasts of
    /// `copies`' pass ([`ForecastCopies`]: the same forecasts, made again only for summons none of
    /// them called; panics when it is another game's); `None`: the forecast's own. One forecast
    /// per stage played; `stages` is read as non-decreasing and at least 1.
    #[allow(clippy::too_many_arguments)]
    pub fn engage_forecast_waves_staged(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], stages: &[i32], sight: ForecastSight, when: ForecastTurn, war: WarTest, copies: Option<&ForecastCopies>, go_on: &dyn Fn(&Forecast) -> bool) -> Result<Vec<Forecast>, &'static str> {
        if let Some(c) = copies {
            assert!(std::ptr::eq(c.game, self), "ForecastCopies of another game");
        }
        self.engage_forecast_waves_in(attacks, target, extra_defenders, stages, sight, when, war, copies, go_on)
    }

    #[allow(clippy::too_many_arguments)]
    fn engage_forecast_waves_in(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], stages: &[i32], sight: ForecastSight, when: ForecastTurn, war: WarTest, shared: Option<&ForecastCopies>, go_on: &dyn Fn(&Forecast) -> bool) -> Result<Vec<Forecast>, &'static str> {
        let stages: Vec<i32> = stages
            .iter()
            .scan(1, |at_least, &r| {
                *at_least = r.max(*at_least);
                Some(*at_least)
            })
            .collect();
        let Some(&total) = stages.last() else { return Ok(Vec::new()) };
        let froms: Vec<PlotIdx> = attacks.iter().map(|a| a.1).collect();
        let p = self.engage_forecast_check(attacks.iter().flat_map(|a| a.0.iter().copied()), &froms, target, sight)?;
        // The battles: each attack's pool in formations, every unit once.
        struct Wave {
            ctx: HitCtx,
            pool: Vec<UnitId>,
            formation: Vec<Place>,
        }
        let mut waves: Vec<Wave> = Vec::new();
        let mut used: Vec<UnitId> = Vec::new();
        let att_slots = self.engage_squad_slots_of(p);
        for (units, from) in attacks {
            let ctx = HitCtx::new(*from, target);
            let mut left: Vec<UnitId> = self.engage_forecast_pool(units, *from, target, when, war).into_iter().filter(|u| !used.contains(u)).collect();
            while !left.is_empty() && waves.len() < FORECAST_MAX_WAVES {
                let formation = self.engage_auto_formation(&left, Side::Attacker, &att_slots, &ctx);
                if formation.is_empty() {
                    break;
                }
                let pool = left.clone();
                left.retain(|u| !formation.iter().any(|q| q.unit == *u));
                used.extend(formation.iter().map(|q| q.unit));
                waves.push(Wave { ctx, pool, formation });
            }
        }
        if waves.is_empty() {
            return Err("no unit can attack there");
        }
        let force: Vec<UnitId> = waves[0].formation.iter().map(|q| q.unit).collect();
        let view0 = self.engage_forecast_view(p, target, &force, extra_defenders, war);
        let own_copies = SummonCopies::new(FORECAST_MAX_ASSAULT_COPIES);
        let made_copies = shared.map_or(&own_copies, |s| &s.memo);
        // The plan of battle `w` against the defenders `alive` (in `view0`'s order); `None`:
        // nobody to fight.
        let plan_of = |w: usize, alive: &[UnitId], gone: &[UnitId]| -> Option<(Plan, Vec<BattleEffect>)> {
            let wave = &waves[w];
            let view = DefView { candidates: alive.to_vec(), on_plot: view0.on_plot.iter().copied().filter(|u| !gone.contains(u)).collect(), declared: view0.declared.clone() };
            let slots = self.engage_squad_slots_of(p);
            let plan = self.engage_plan_finish(wave.ctx, slots, wave.pool.clone(), wave.formation.clone(), wave.formation.clone(), view, Some(made_copies)).ok()?;
            let pre = plan.scratch.as_deref().unwrap_or(self).engage_pre_battle(&plan.setup);
            Some((plan, pre))
        };
        let first = plan_of(0, &view0.candidates, &[]).ok_or("there is nobody to fight there")?;
        let seed = seed_of(&[self.engage_forecast_seed(&first.0.setup), waves.len() as u32, 0x5741_5645]);
        let mut plans: std::collections::BTreeMap<(usize, Vec<UnitId>), Option<(Plan, Vec<BattleEffect>)>> = std::collections::BTreeMap::new();
        plans.insert((0, view0.candidates.clone()), Some(first));
        let mut rng = Rng::new(seed);
        // Per unit: (side, fell, escaped, committed in some run).
        let mut stat: std::collections::BTreeMap<UnitId, (Side, i64, i64)> = std::collections::BTreeMap::new();
        let (mut wiped, mut falls, mut repulsed, mut won) = (0i64, 0i64, 0i64, 0i64);
        let mut out: Vec<Forecast> = Vec::new();
        for played in 1..=total {
            let mut ov = UnitOverlay::with_declared(view0.declared.as_ref());
            let mut alive: Vec<UnitId> = view0.candidates.clone();
            let mut gone: Vec<UnitId> = Vec::new();
            let mut last = [false, false];
            let mut last_won = false;
            let mut fell_plot = false;
            for w in 0..waves.len() {
                let key = (w, alive.clone());
                if !plans.contains_key(&key) {
                    let made = plan_of(w, &alive, &gone);
                    plans.insert(key.clone(), made);
                }
                let Some((plan, pre)) = plans[&key].as_ref() else { break };
                let g = plan.scratch.as_deref().unwrap_or(self);
                let s = &plan.setup;
                let n = s.units.len();
                let b = g.engage_sample_battle(s, &plan.view, pre, &mut ov, &mut rng, false);
                for i in 0..n {
                    let u = s.units[i];
                    if g.units[u].battle_summon || b.fate[i] == SampleFate::Off {
                        continue;
                    }
                    let side = s.sides[i];
                    let e = stat.entry(u).or_insert((side, 0, 0));
                    let leaves = match b.fate[i] {
                        SampleFate::Fell => {
                            e.1 += 1;
                            true
                        }
                        SampleFate::Withdrew => {
                            e.2 += 1;
                            !s.in_city
                        }
                        _ => false,
                    };
                    if side == Side::Defender {
                        if leaves {
                            alive.retain(|&x| x != u);
                            gone.push(u);
                        } else {
                            ov.set_damage(u, damage_from_hp(b.end_hp[i], s.fighters[i].max_hp));
                        }
                    }
                }
                last = b.down;
                last_won = b.loser == Some(Side::Defender);
                // The defenders lost outside a city: the survivors are pushed back, and the plot
                // falls when each has somewhere to go.
                if last_won && !s.in_city && !alive.is_empty() && self.engage_all_pushable(&alive, s.ctx.from) {
                    alive.clear();
                }
                // The defenders lost with none left: the plot falls. Won by them, it is empty:
                // the next battle (another order) walks in.
                if alive.is_empty() && (b.down[1] || (last_won && !s.in_city)) && (last_won || w + 1 < waves.len()) {
                    fell_plot = true;
                    last_won = true;
                    break;
                }
            }
            if fell_plot {
                falls += 1;
            }
            if last_won {
                won += 1;
            }
            if fell_plot || last[1] {
                wiped += 1;
            }
            if !fell_plot && last[0] {
                repulsed += 1;
            }
            // The stages these runs complete.
            let mut stop = false;
            while out.len() < stages.len() && stages[out.len()] == played {
                let r = played as i64;
                let per_mille = |k: i64| (k * 1000 / r) as i32;
                let side_sum = |side: Side, k: usize| -> i32 { (stat.values().filter(|e| e.0 == side).map(|e| if k == 1 { e.1 } else { e.2 }).sum::<i64>() * 100 / r) as i32 };
                let order = waves.iter().flat_map(|w| w.formation.iter().map(|q| q.unit)).chain(view0.candidates.iter().copied());
                let per = order.filter_map(|u| stat.get(&u).map(|e| PreviewFighter { unit: u, side: e.0, fall_pct: (e.1 * 100 / r) as i32, escape_pct: (e.2 * 100 / r) as i32 })).collect();
                let f = Forecast {
                    runs: played,
                    wiped_permille: per_mille(wiped),
                    falls_permille: per_mille(falls),
                    repulsed_permille: per_mille(repulsed),
                    won_permille: per_mille(won),
                    lost_x100: [side_sum(Side::Attacker, 1), side_sum(Side::Defender, 1)],
                    escaped_x100: [side_sum(Side::Attacker, 2), side_sum(Side::Defender, 2)],
                    per,
                };
                stop = out.len() + 1 == stages.len() || !go_on(&f);
                out.push(f);
                if stop {
                    break;
                }
            }
            if stop {
                break;
            }
        }
        Ok(out)
    }

    /// The forecast of a turn's assault on `target` (docs/ENGAGEMENTS.md, "Pressing on at a city:
    /// the assault"): the battles of [`Game::engage_forecast_waves`] with the attackers pressing
    /// on as the rules allow. On a city a unit that fought as an attacker and lives may attack it
    /// again, up to [`Game::engage_assault_battles`] battles a turn (with `ForecastTurn::Now`, the
    /// battles it has fought there this turn counted), so a unit that fought is able to again;
    /// elsewhere each unit fights once. Before each battle the entry of `attacks` with the most
    /// units able to attack (alive, a battle left) fights from its plot (ties: the earlier entry;
    /// the order of the AI's strike, which orders from the plot with the most) with the strongest
    /// of those units' squads, as the real fight picks it (`squads.rs`: their squads on that plot,
    /// each with its units able; units in no squad there form squads of the auto formation;
    /// unlike [`Game::engage_forecast_if`] and the waves, which take the pool as one force in the
    /// auto formation). The squads are read from the game's state: the damage of the run's
    /// earlier battles is carried into the battle, not into the choice of the squad, as for the
    /// defenders. A battle whose formation holds a unit pressing on is not struck by the city's
    /// buildings (assault.rs). In each run the battles go on until the plot falls, no unit can
    /// attack, or [`FORECAST_MAX_ASSAULT_BATTLES`] battles; the defenders as in
    /// `engage_forecast_waves` (the fallen and fled gone, the survivors' damage kept). A run that
    /// would need a plan past the bounds of [`FORECAST_MAX_ASSAULT_PLANS`] is cut short and left
    /// out: the chances and losses are over the runs played to their end (`runs` counts every run
    /// played).
    ///
    /// The result as `engage_forecast_waves`'s (the plot falls by the last battle, the last
    /// battle's verdict and lines); `per`: every unit committed in some run, the attackers in the
    /// order of `attacks` then the defenders, with its chance to fall and to escape (withdrew in
    /// some battle and did not fall) over the turn; losses over the turn. Sampled on a seed of its
    /// own (the first battle's set-up, the entries). `Err`: as `engage_forecast_waves`.
    pub fn engage_forecast_assault(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn) -> Result<Forecast, &'static str> {
        self.engage_forecast_assault_war(attacks, target, extra_defenders, runs, sight, when, WarTest::AtWar)
    }

    /// [`Game::engage_forecast_assault`] under `war` (as [`Game::engage_forecast_waves_war`]).
    #[allow(clippy::too_many_arguments)]
    pub fn engage_forecast_assault_war(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], runs: i32, sight: ForecastSight, when: ForecastTurn, war: WarTest) -> Result<Forecast, &'static str> {
        let mut out = self.engage_forecast_assault_staged(attacks, target, extra_defenders, &[runs], sight, when, war, |_| false)?;
        Ok(out.pop().expect("one forecast for one stage"))
    }

    /// [`Game::engage_forecast_assault_war`] played in stages: the forecast after `stages[0]` runs
    /// and, while `go_on` says so of the last one, after `stages[1]` runs, and so on. A stage's
    /// forecast is the one a call with its runs returns (the runs do not change the forecast's
    /// seed, so a shorter forecast is the first runs of a longer one), while the battle plans,
    /// which cost the most, are made once for all the stages: a decision that looks again with
    /// more runs when its first look is close to a bar (`ffh-ai`'s `forecast::decide_assault`)
    /// pays for them once. One forecast per stage played (`go_on` is asked after each but the
    /// last); `stages` is read as non-decreasing and at least 1.
    #[allow(clippy::too_many_arguments)]
    pub fn engage_forecast_assault_staged(&self, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extra_defenders: &[UnitId], stages: &[i32], sight: ForecastSight, when: ForecastTurn, war: WarTest, go_on: impl Fn(&Forecast) -> bool) -> Result<Vec<Forecast>, &'static str> {
        use std::collections::BTreeMap;
        let stages: Vec<i32> = stages
            .iter()
            .scan(1, |at_least, &r| {
                *at_least = r.max(*at_least);
                Some(*at_least)
            })
            .collect();
        let Some(&total) = stages.last() else { return Ok(Vec::new()) };
        let froms: Vec<PlotIdx> = attacks.iter().map(|a| a.1).collect();
        let p = self.engage_forecast_check(attacks.iter().flat_map(|a| a.0.iter().copied()), &froms, target, sight)?;
        let city = self.map.plots[target].plot_city.is_some_and(|c| self.cities.contains(c));
        let most = if city { self.engage_assault_battles() } else { 1 };
        // The attackers (each in the first entry that holds it), their entry, the battles each has
        // left this turn and whether it has begun its assault there.
        let mut units: Vec<UnitId> = Vec::new();
        let mut entry: Vec<usize> = Vec::new();
        let mut left0: Vec<i32> = Vec::new();
        let mut begun0: Vec<bool> = Vec::new();
        let ctxs: Vec<HitCtx> = attacks.iter().map(|a| HitCtx::new(a.1, target)).collect();
        for (k, (pool, from)) in attacks.iter().enumerate() {
            for u in self.engage_forecast_pool(pool, *from, target, when, war) {
                if units.contains(&u) {
                    continue;
                }
                let fought = if city && when == ForecastTurn::Now { self.unit_assault_count(u, target) } else { 0 };
                if fought >= most {
                    continue;
                }
                units.push(u);
                entry.push(k);
                left0.push(most - fought);
                begun0.push(fought > 0);
            }
        }
        // The next battle: the entry with the most units able to attack, and those units (indices
        // into `units`).
        let next = |left: &[i32], dead: &[bool]| -> Option<(usize, Vec<usize>)> {
            let mut best: Option<(usize, Vec<usize>)> = None;
            for k in 0..attacks.len() {
                let able: Vec<usize> = (0..units.len()).filter(|&i| entry[i] == k && left[i] > 0 && !dead[i]).collect();
                if !able.is_empty() && best.as_ref().map_or(true, |b| able.len() > b.1.len()) {
                    best = Some((k, able));
                }
            }
            best
        };
        // The battle's attackers as the real fight picks them from the units able: the strongest
        // of their squads on the plot (`squads.rs`; units in no squad, or not on the plot, form
        // squads of the auto formation).
        let mut forms: BTreeMap<(usize, Vec<usize>), Vec<Place>> = BTreeMap::new();
        let mut form_of = |k: usize, able: &[usize]| -> Vec<Place> {
            forms
                .entry((k, able.to_vec()))
                .or_insert_with(|| {
                    let pool: Vec<UnitId> = able.iter().map(|&i| units[i]).collect();
                    let squads = self.engage_attacking_squads(attacks[k].1, &pool, &ctxs[k]);
                    self.engage_strongest_squad(&squads, Side::Attacker, &ctxs[k]).map_or_else(Vec::new, |i| squads[i].places.clone())
                })
                .clone()
        };
        let Some((k0, able0)) = next(&left0, &vec![false; units.len()]) else { return Err("no unit can attack there") };
        let form0 = form_of(k0, &able0);
        if form0.is_empty() {
            return Err("no unit can attack there");
        }
        let force: Vec<UnitId> = form0.iter().map(|q| q.unit).collect();
        let view0 = self.engage_forecast_view(p, target, &force, extra_defenders, war);
        let made_copies = SummonCopies::new(FORECAST_MAX_ASSAULT_COPIES);
        // The plan of a battle of entry `k` in `formation` against the defenders `alive` (in
        // `view0`'s order); `None`: nobody to fight.
        let plan_of = |k: usize, formation: &[Place], alive: &[UnitId]| -> Option<(Plan, Vec<BattleEffect>)> {
            let on_plot = view0.on_plot.iter().copied().filter(|u| alive.contains(u) || !view0.candidates.contains(u)).collect();
            let view = DefView { candidates: alive.to_vec(), on_plot, declared: view0.declared.clone() };
            let slots = self.engage_squad_slots_of(p);
            let pool: Vec<UnitId> = formation.iter().map(|q| q.unit).collect();
            let plan = self.engage_plan_finish(ctxs[k], slots, pool, formation.to_vec(), formation.to_vec(), view, Some(&made_copies)).ok()?;
            let pre = plan.scratch.as_deref().unwrap_or(self).engage_pre_battle(&plan.setup);
            Some((plan, pre))
        };
        let first = plan_of(k0, &form0, &view0.candidates).ok_or("there is nobody to fight there")?;
        let seed = seed_of(&[self.engage_forecast_seed(&first.0.setup), attacks.len() as u32, units.len() as u32, 0x4153_4c54]);
        // Plans by (entry, formation, the defenders left): units able that the formation leaves
        // out (a reserve that fell, say) do not change the battle.
        type Key = (usize, Vec<Place>, Vec<UnitId>);
        let mut plans: BTreeMap<Key, Option<(Plan, Vec<BattleEffect>)>> = BTreeMap::new();
        // The battles past the bound on plans with summons (their plan is not made).
        let mut past_bound: std::collections::BTreeSet<Key> = std::collections::BTreeSet::new();
        let (mut built, mut copies) = (1usize, first.0.scratch.is_some() as usize);
        plans.insert((k0, form0, view0.candidates.clone()), Some(first));
        let mut rng = Rng::new(seed);
        let n = units.len();
        // Over the runs counted (not cut short by a bound), per attacker (index into `units`) and
        // per defender: runs it fought in, fell, escaped.
        let (mut att_in, mut att_fell, mut att_esc) = (vec![false; n], vec![0i64; n], vec![0i64; n]);
        let mut def_stat: BTreeMap<UnitId, (i64, i64)> = BTreeMap::new();
        let (mut wiped, mut falls, mut repulsed, mut won, mut counted) = (0i64, 0i64, 0i64, 0i64, 0i64);
        let mut out: Vec<Forecast> = Vec::new();
        for played in 1..=total {
            // The run needed a battle past the bounds: it is left out of the forecast.
            let mut cut = false;
            let mut ov = UnitOverlay::with_declared(view0.declared.as_ref());
            let mut alive: Vec<UnitId> = view0.candidates.clone();
            let (mut left, mut begun) = (left0.clone(), begun0.clone());
            let (mut dead, mut withdrew, mut fought) = (vec![false; n], vec![false; n], vec![false; n]);
            // This run's defenders: (fought, fell, withdrew).
            let mut defs: BTreeMap<UnitId, (bool, bool, bool)> = BTreeMap::new();
            let (mut last, mut last_won, mut fell_plot) = ([false, false], false, false);
            let mut battles = 0;
            while battles < FORECAST_MAX_ASSAULT_BATTLES {
                let Some((k, able)) = next(&left, &dead) else { break };
                let formation = form_of(k, &able);
                if formation.is_empty() {
                    // (Nobody of these can be placed: they attack no more.)
                    for &i in &able {
                        left[i] = 0;
                    }
                    continue;
                }
                let key = (k, formation, alive.clone());
                if !plans.contains_key(&key) {
                    // Bounded in memory and time (FORECAST_MAX_ASSAULT_PLANS): a battle past the
                    // bounds is not played (the run is cut short).
                    if built >= FORECAST_MAX_ASSAULT_PLANS {
                        cut = true;
                        break;
                    }
                    built += 1;
                    let mut made = plan_of(key.0, &key.1, &alive);
                    if made.as_ref().is_some_and(|m| m.0.scratch.is_some()) {
                        copies += 1;
                        if copies > FORECAST_MAX_ASSAULT_COPIES_MADE {
                            made = None;
                            past_bound.insert(key.clone());
                        } else if plans.values().flatten().filter(|m| m.0.scratch.is_some()).count() >= FORECAST_MAX_ASSAULT_COPIES {
                            plans.retain(|_, m| m.as_ref().map_or(true, |m| m.0.scratch.is_none()));
                        }
                    }
                    plans.insert(key.clone(), made);
                }
                let Some((plan, pre)) = plans[&key].as_ref() else {
                    cut = past_bound.contains(&key);
                    break;
                };
                let g = plan.scratch.as_deref().unwrap_or(self);
                let s = &plan.setup;
                let index = |u: UnitId| units.iter().position(|&x| x == u);
                let pressed = key.1.iter().any(|q| index(q.unit).is_some_and(|i| begun[i]));
                let b = g.engage_sample_battle(s, &plan.view, pre, &mut ov, &mut rng, pressed);
                battles += 1;
                for i in 0..s.units.len() {
                    let u = s.units[i];
                    if g.units[u].battle_summon {
                        continue;
                    }
                    if s.sides[i] == Side::Attacker {
                        let Some(j) = index(u) else { continue };
                        // Every attacker of the battle has fought it, one that sat out too
                        // (apply.rs counts the assault's battles of each).
                        left[j] -= 1;
                        begun[j] = true;
                        match b.fate[i] {
                            SampleFate::Off => {}
                            SampleFate::Fell => {
                                fought[j] = true;
                                dead[j] = true;
                            }
                            fate => {
                                fought[j] = true;
                                withdrew[j] |= fate == SampleFate::Withdrew;
                            }
                        }
                        if !dead[j] {
                            ov.set_damage(u, damage_from_hp(b.end_hp[i], s.fighters[i].max_hp));
                        }
                        continue;
                    }
                    if b.fate[i] == SampleFate::Off {
                        continue;
                    }
                    let e = defs.entry(u).or_insert((false, false, false));
                    e.0 = true;
                    let leaves = match b.fate[i] {
                        SampleFate::Fell => {
                            e.1 = true;
                            true
                        }
                        SampleFate::Withdrew => {
                            e.2 = true;
                            !s.in_city
                        }
                        _ => false,
                    };
                    if leaves {
                        alive.retain(|&x| x != u);
                    } else {
                        ov.set_damage(u, damage_from_hp(b.end_hp[i], s.fighters[i].max_hp));
                    }
                }
                last = b.down;
                last_won = b.loser == Some(Side::Defender);
                // The defenders lost outside a city: the survivors are pushed back, and the plot
                // falls when each has somewhere to go.
                if last_won && !s.in_city && !alive.is_empty() && self.engage_all_pushable(&alive, s.ctx.from) {
                    alive.clear();
                }
                // The defenders lost with none left: the plot falls. Won by them, it is empty:
                // the next battle, if any, walks in.
                let more = battles < FORECAST_MAX_ASSAULT_BATTLES && next(&left, &dead).is_some();
                if alive.is_empty() && (b.down[1] || (last_won && !s.in_city)) && (last_won || more) {
                    fell_plot = true;
                    last_won = true;
                    break;
                }
            }
            if !cut {
                counted += 1;
                falls += fell_plot as i64;
                won += last_won as i64;
                wiped += (fell_plot || last[1]) as i64;
                repulsed += (!fell_plot && last[0]) as i64;
                for j in (0..n).filter(|&j| fought[j]) {
                    att_in[j] = true;
                    if dead[j] {
                        att_fell[j] += 1;
                    } else if withdrew[j] {
                        att_esc[j] += 1;
                    }
                }
                for (u, (_, fell, fled)) in defs {
                    let e = def_stat.entry(u).or_insert((0, 0));
                    if fell {
                        e.0 += 1;
                    } else if fled {
                        e.1 += 1;
                    }
                }
            }
            // The stages these runs complete: rates over the runs counted (with none counted, a
            // forecast of nothing: the plot does not fall and no one is lost).
            let mut stop = false;
            while out.len() < stages.len() && stages[out.len()] == played {
                let r = counted.max(1);
                let per_mille = |k: i64| (k * 1000 / r) as i32;
                let x100 = |k: i64| (k * 100 / r) as i32;
                let per: Vec<PreviewFighter> = (0..n)
                    .filter(|&j| att_in[j])
                    .map(|j| PreviewFighter { unit: units[j], side: Side::Attacker, fall_pct: x100(att_fell[j]), escape_pct: x100(att_esc[j]) })
                    .chain(view0.candidates.iter().filter_map(|&u| def_stat.get(&u).map(|e| PreviewFighter { unit: u, side: Side::Defender, fall_pct: x100(e.0), escape_pct: x100(e.1) })))
                    .collect();
                let f = Forecast {
                    runs: played,
                    wiped_permille: per_mille(wiped),
                    falls_permille: per_mille(falls),
                    repulsed_permille: per_mille(repulsed),
                    won_permille: per_mille(won),
                    lost_x100: [x100(att_fell.iter().sum()), x100(def_stat.values().map(|e| e.0).sum())],
                    escaped_x100: [x100(att_esc.iter().sum()), x100(def_stat.values().map(|e| e.1).sum())],
                    per,
                };
                stop = out.len() + 1 == stages.len() || !go_on(&f);
                out.push(f);
                if stop {
                    break;
                }
            }
            if stop {
                break;
            }
        }
        Ok(out)
    }
}

/// At most this many battles in a forecast of battles that follow one another
/// ([`Game::engage_forecast_waves`]).
pub const FORECAST_MAX_WAVES: usize = 8;

/// At most this many battles in a forecast of an assault ([`Game::engage_forecast_assault`]): each
/// unit fights at most `ENGAGEMENT_ASSAULT_BATTLES` (3) of them, so 24 is eight formations' worth.
pub const FORECAST_MAX_ASSAULT_BATTLES: usize = 24;

/// The bounds of a forecast of an assault ([`Game::engage_forecast_assault`]) in memory and time:
/// at most this many battle plans made (one per attacking squad and defenders left); a plan with
/// summons holds a copy of the game (unbounded, small squads and many defenders' states ran a game
/// out of memory): at most [`FORECAST_MAX_ASSAULT_COPIES`] such plans kept at once (when full, they
/// are dropped and made again when needed) and [`FORECAST_MAX_ASSAULT_COPIES_MADE`] made in all.
/// The plans with the same summons share one copy, from the forecast's memo of the copies it made
/// (`SummonCopies`, which keeps [`FORECAST_MAX_ASSAULT_COPIES`] as well; the waves keep one too),
/// so the last bound counts the plans with summons, not the copies (a forecast makes at most a
/// few). A run that needs a plan past a bound is cut short and left out of the forecast. Counted
/// as the city not falling, as before, the runs cut short made a forecast read low: 13% of the
/// AI's assault calls on seeds 1-12 had runs cut, almost all by the copy bound, and against the
/// same forecast unbounded they read 230 per mille low on average; left out, 9 high
/// (docs/AI_LOG.md, "Cut runs left out of the assault forecast"). Playing them out instead took
/// 4% more of a game's CPU and longer slowest turns, and took the same cities for the same losses
/// at the decisions it moved (docs/AI_LOG.md, "The copy bound counts the copies"; not kept).
pub const FORECAST_MAX_ASSAULT_PLANS: usize = 256;
pub const FORECAST_MAX_ASSAULT_COPIES: usize = 2;
pub const FORECAST_MAX_ASSAULT_COPIES_MADE: usize = 24;

/// At most this many copies of the game kept by a [`ForecastCopies`] (the least recently used
/// dropped first). On the AI's estimate of every city before each civilization's turn (seeds 1,
/// 4, 6 and 9, 300 turns) the shared memo made 5,111 copies where each forecast's own made 18,235
/// (docs/PERF.md, "Layer 1's estimate every turn").
pub const FORECAST_SHARED_COPIES: usize = 8;

/// When a hypothetical attack ([`Game::engage_forecast_if`]) is made: the attackers that stand on
/// the plot it comes from attack with what they have left this turn, or on their next turn.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ForecastTurn {
    /// Now: a unit on `from` attacks only if it can now (moves and an attack left), as the real
    /// fight picks it.
    Now,
    /// On the attacker's next turn: its moves and attacks restored (the defender's forecast of
    /// an enemy stack, made during the defender's turn).
    Next,
}

/// Whose sight a hypothetical forecast ([`Game::engage_forecast_if`]) respects.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ForecastSight {
    /// The attacker's, as the preview: a target its team does not see is refused.
    Attacker,
    /// The defender's own forecast of an attack on its plot: no sight test.
    Defender,
}
