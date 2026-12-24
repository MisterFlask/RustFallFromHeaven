//! The squads of a battle (docs/ENGAGEMENTS.md, "Squads"; the squads themselves are
//! `army/squad.rs`): one battle is one squad of the attacker against one squad of the defender.
//!
//! **The attacking squad.** The attacker's squads on the plot it attacks from, each with those
//! of its units that can attack the plot (the others leave their cells empty). The order names
//! one; without one, the strongest (the sum of its fighting units' A against nobody in
//! particular, a large unit's counting double; ties: the first in order) fights.
//!
//! **The defending squad** (the owner's rule, 2026-11-21: first who has fought least, then the
//! best). The defenders' squads on the defended plot (each owner's), each with those of its units
//! that are candidates. A squad made only of city guards defends only when no other squad can
//! (docs/SIEGES.md; the owner's decision, 2026-11-30): while a squad holds a unit that is no guard,
//! the guards' squads are left out of the choice and stay in the reserve. Of the rest, only the
//! squads that fought the fewest battles this game turn
//! (`Game::squad_fought_this_turn`, attacking or defending; units in no squad count 0) may
//! fight, so no squad fights a second battle in a turn before every other has fought one. Of
//! those, with one, it fights; with several, each is played against the attacking squad
//! `ENGAGEMENT_DEFENSE_PICK_RUNS` times on a private RNG seeded from the battle (no draw of the
//! game's RNG), and the squad with the best result for the defender fights: the most attacker HP
//! lost less defender HP lost, each unit's loss in permille of its HP; ties: the first in order.
//! The other candidates are the defender's reserve.
//!
//! Units that stand in no squad (an attack from a ship, a defender aboard a transport) are formed
//! into squads of their own by the auto formation, after the others.
//!
//! **A commissioned army** (docs/MUSTER.md, section 7) fields the one squad dealt from its units
//! that can fight this battle ([`Game::squad_layouts_among`]); its other units are its reserve and
//! form no squads. In the defender's rule its dealt squad counts as its unit that fought most
//! ([`Game::squad_fought_for`]).

use super::arrange::Place;
use super::engage::Setup;
use super::formation::{self, Side};
use super::slots::Slots;
use super::stats::HitCtx;
use crate::army::{SquadBody, SQUAD_LANES};
use crate::game::Game;
use crate::ids::*;
use crate::rng::Rng;

/// A squad that can fight on one side of a battle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSquad {
    /// The squad (`None`: units that stand in no squad, formed for this battle).
    pub squad: Option<SquadId>,
    pub owner: PlayerId,
    pub body: SquadBody,
    /// Its number within its body on its plot (1-based; 0 for units in no squad).
    pub number: u32,
    /// Its units that fight, in their cells.
    pub places: Vec<Place>,
}

impl FieldSquad {
    pub fn units(&self) -> Vec<UnitId> {
        self.places.iter().map(|p| p.unit).collect()
    }
}

impl Game {
    /// The squads of `units` (all on `plot`), each owner's in the order of
    /// [`Game::squad_layouts_at`], keeping only the units in `units`; the units that stand in no
    /// squad formed into squads of their own by the auto formation of side `side`.
    pub fn engage_field_squads(&self, plot: PlotIdx, units: &[UnitId], side: Side, ctx: &HitCtx) -> Vec<FieldSquad> {
        let mut owners: Vec<PlayerId> = units.iter().map(|&u| self.units[u].owner).collect();
        owners.sort();
        owners.dedup();
        let mut out: Vec<FieldSquad> = Vec::new();
        let mut placed: Vec<UnitId> = Vec::new();
        for p in owners {
            let (layouts, reserve) = self.squad_layouts_dealt(p, plot, Some(units));
            // (A commissioned army's reserve is in no squad of this battle.)
            placed.extend(reserve.into_iter().map(|(u, _)| u));
            let numbers = Game::squad_numbers(&layouts);
            for (l, n) in layouts.iter().zip(numbers) {
                let places: Vec<Place> = l
                    .units()
                    .into_iter()
                    .filter(|(u, _)| units.contains(u))
                    .map(|(u, c)| Place { unit: u, lane: c % SQUAD_LANES, row: c / SQUAD_LANES })
                    .collect();
                if places.is_empty() {
                    continue;
                }
                placed.extend(places.iter().map(|p| p.unit));
                out.push(FieldSquad { squad: l.squad, owner: p, body: l.body, number: n, places });
            }
        }
        // Units in no squad: squads of the auto formation, one after the other, by owner.
        let mut rest: Vec<UnitId> = units.iter().copied().filter(|u| !placed.contains(u) && self.unit_engages_on_land(*u)).collect();
        while !rest.is_empty() {
            let owner = self.units[rest[0]].owner;
            let same: Vec<UnitId> = rest.iter().copied().filter(|&u| self.units[u].owner == owner).collect();
            let slots = self.engage_squad_slots_of(owner);
            let f = self.engage_auto_formation(&same, side, &slots, ctx);
            if f.is_empty() {
                break;
            }
            rest.retain(|u| !f.iter().any(|p| p.unit == *u));
            out.push(FieldSquad { squad: None, owner, body: SquadBody::Loose, number: 0, places: f });
        }
        out
    }

    /// The attacker's squads in `pool` on `from` (module comment).
    pub fn engage_attacking_squads(&self, from: PlotIdx, pool: &[UnitId], ctx: &HitCtx) -> Vec<FieldSquad> {
        self.engage_field_squads(from, pool, Side::Attacker, ctx)
    }

    /// A player's Military State move into battle. If the group points to one
    /// force, use that force's strongest line. Distinct heroes count separately
    /// even though both have a loose body. Mixed orders keep the normal default.
    pub(crate) fn engage_moving_squad(&self, from: PlotIdx, to: PlotIdx, pool: &[UnitId], members: &[UnitId]) -> Option<SquadId> {
        let ctx = HitCtx::new(from, to);
        let mut lines = self.engage_attacking_squads(from, pool, &ctx);
        let mut matches = lines.iter().filter(|line| line.places.iter().any(|p| members.contains(&p.unit)));
        let first = matches.next()?;
        if matches.any(|line| line.body != first.body || first.body == SquadBody::Loose) {
            return None;
        }
        if first.body == SquadBody::Loose {
            return first.squad;
        }
        let body = first.body;
        lines.retain(|line| line.body == body);
        let best = self.engage_strongest_squad(&lines, Side::Attacker, &ctx)?;
        lines[best].squad
    }

    /// The battles field squad `s` counts in the defender's rule (module comment).
    pub fn engage_squad_fought(&self, s: &FieldSquad) -> i32 {
        self.squad_fought_for(s.squad, s.body, &s.units())
    }

    /// How many battles `squads` (of [`Game::engage_field_squads`] over `units`) can field one
    /// after another: one each, a commissioned army's dealt squad as many as its units there in
    /// `units` fill squads (`ceil(places / player_squad_places)`).
    pub fn engage_field_squad_battles(&self, squads: &[FieldSquad], units: &[UnitId]) -> usize {
        squads
            .iter()
            .map(|s| match s.body {
                SquadBody::Army(a) if self.army_squads_dealt(a) => {
                    let cap = self.player_squad_places(s.owner).max(1);
                    // Escorts still belong to their parent army. Their hero's squad already
                    // counts once, so they must not buy another battle for the army.
                    let places: i32 = units.iter()
                        .filter(|&&u| self.units[u].army == Some(a) && !squads.iter().any(|other| {
                            other.body == SquadBody::Loose && other.places.iter().any(|pos| pos.unit == u)
                        }))
                        .map(|&u| self.unit_squad_places(u)).sum();
                    ((places + cap - 1) / cap).max(1) as usize
                }
                _ => 1,
            })
            .sum()
    }

    /// The same strength ranking for a battle and the player's choice of a whole force.
    pub fn engage_formation_power(&self, places: &[Place], side: Side, ctx: &HitCtx) -> i64 {
        places.iter().map(|p| self.engage_a_alone(p.unit, side, ctx) as i64 * (1 + self.unit_engage_large(p.unit) as i64)).sum()
    }

    /// The strongest of `squads` on side `side` (module comment): its index.
    pub fn engage_strongest_squad(&self, squads: &[FieldSquad], side: Side, ctx: &HitCtx) -> Option<usize> {
        let mut best: Option<(usize, i64)> = None;
        for (i, s) in squads.iter().enumerate() {
            let v = self.engage_formation_power(&s.places, side, ctx);
            if best.map_or(true, |(_, b)| v > b) {
                best = Some((i, v));
            }
        }
        best.map(|(i, _)| i)
    }

    /// The defenders' squad that fights the attacking formation `att` (module comment): its
    /// index in `squads`.
    pub(crate) fn engage_pick_defending_squad(&self, ctx: &HitCtx, slots: &Slots, att: &[Place], candidates: &[UnitId], squads: &[FieldSquad]) -> usize {
        // The guards are the last line: their squads only when no other squad can fight.
        let soldiers = |s: &FieldSquad| s.places.iter().any(|p| !self.unit_is_city_guard(p.unit));
        let any_soldiers = squads.iter().any(soldiers);
        let may: Vec<usize> = (0..squads.len()).filter(|&i| !any_soldiers || soldiers(&squads[i])).collect();
        let fought = |s: &FieldSquad| self.engage_squad_fought(s);
        let fewest = may.iter().map(|&i| fought(&squads[i])).min().unwrap_or(0);
        let eligible: Vec<usize> = may.into_iter().filter(|&i| fought(&squads[i]) == fewest).collect();
        if eligible.len() <= 1 || att.is_empty() {
            return eligible.first().copied().unwrap_or(0);
        }
        let runs = self.d.defines.engagement_defense_pick_runs.max(1);
        let mut words: Vec<u32> = vec![self.game_turn() as u32, ctx.to.0, ctx.from.map_or(u32::MAX, |p| p.0)];
        words.extend(att.iter().map(|p| p.unit.0));
        let mut best: Option<(usize, i64)> = None;
        for &i in &eligible {
            let def = squads[i].places.clone();
            if def.is_empty() {
                continue;
            }
            let Ok(setup) = self.engage_setup_placed(*ctx, self.engage_def_slots(slots, squads[i].owner), att.to_vec(), def, candidates.to_vec(), &[]) else { continue };
            let mut rng = Rng::new(seed_of(&words));
            let mut score: i64 = 0;
            for _ in 0..runs {
                score += self.engage_pick_score(&setup, &mut rng);
            }
            if best.map_or(true, |(_, b)| score > b) {
                best = Some((i, score));
            }
        }
        best.map_or(eligible[0], |(i, _)| i)
    }

    /// One quiet battle of `setup` for the defender's choice: the attacker's HP lost less the
    /// defender's, each unit's loss in permille of its HP.
    fn engage_pick_score(&self, setup: &Setup, rng: &mut Rng) -> i64 {
        let setup = &*setup.for_battle(rng);
        let n = setup.units.len();
        let hp: Vec<i32> = (0..n).map(|i| super::engage::hp_from_damage(self.units[setup.units[i]].damage, setup.fighters[i].max_hp)).collect();
        let sat_out = setup.initial_sat_out();
        let (f, map) = setup.battle(&sat_out, &hp);
        let out = formation::resolve_quiet(&f, rng);
        let mut score = 0i64;
        for (k, end) in out.fighters.iter().enumerate() {
            let i = map.get(k).copied().unwrap_or(usize::MAX);
            if i >= n {
                continue;
            }
            let start = hp[i].max(1) as i64;
            let lost = (start - end.hp.max(0) as i64).max(0) * 1000 / start;
            score += if setup.sides[i] == Side::Attacker { lost } else { -lost };
        }
        score
    }
}

/// FNV-1a over the words (the defender's choice's seed).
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
