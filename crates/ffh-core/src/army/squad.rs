//! Squads (the owner's design, 2026-11-21; docs/ENGAGEMENTS.md, "Squads"): the units a battle
//! commits. Every land fighting unit stands in a squad: a grid of 3 rows (front, middle, rear) by
//! 3 lanes holding up to `ENGAGEMENT_SQUAD_PLACES` (5) places, a large unit filling two cells side
//! by side in one row and counting 2. One battle is one squad against one squad.
//!
//! **Where squads live.** Each squad belongs to a body ([`SquadBody`]): an army, a city's garrison,
//! a city's guards (`Guard`: only that city's guard units, and they stand in no other; docs/SIEGES.md;
//! always Auto: no command moves, re-homes, hand-sets or sorts a guard), or none (`Loose`: heroes, summons, animals, the barbarians' units, a unit on its way to a
//! waypoint, any unit in no army and no garrison; mages and recon units are army units and stand
//! in their army's or garrison's squads). An army unit stands only in its own army's or garrison's
//! squads; a unit of no body may stand in any squad of its owner on its plot (a hero in an army's
//! squad), and holds its cell only while it is on that plot.
//!
//! **Auto and hand-set.** A squad is Auto until the player moves a unit in or out of it: an Auto
//! squad is arranged by the rules' auto formation (its strength order by each unit's attack rating)
//! whenever it is read. A hand-set squad keeps its
//! units' cells (`Unit::squad_cell`); a unit that dies leaves its cell empty.
//!
//! **The layout** ([`Game::squad_layouts_at`]) is what the squads of a player on a plot are, read
//! from the units' `squad` and `squad_cell` and settled by one rule, so a battle or a view between
//! two syncs sees a consistent layout. Each unit keeps its squad and cell when they are valid
//! (the squad is its owner's, of a body that accepts it on this plot, the cell free and in the
//! grid, room left); every other unit **arrives**: it joins the first squad, in order (armies by
//! id, then the garrison, then the loose squads; within a body by squad id), that accepts it, has
//! room for its places and a free cell (two side by side for a large unit) in its best row (the
//! first of its rank order); with none, it forms a new squad of one. Deterministic, no RNG.
//!
//! **The sync** ([`Game::player_squad_sync`], run with the army sync after every command and in
//! each player's turn) writes the layouts back: new squads get ids, every unit its squad and cell,
//! and squads no unit holds are gone. A squad of two or more units, or a hand-set one, whose units
//! all left its body for one other body together (a whole squad split off into a new army, an
//! army merged into another) moves to that body; a lone unit of an Auto squad arrives instead. A squad that ends up on
//! two plots stays on the first (by plot index); the units on the other form a new squad there.
//!
//! **Commands** ([`Game::squad_move`], [`Game::squad_set_auto`], [`Game::squad_auto_sort`]): a
//! move to a squad of another army or the garrison first moves the unit to that body
//! ([`Game::squad_rehome`]), into a free cell (no swap); a
//! move of one unit to a cell of a squad (a unit there of the same size swaps with it) or to a new
//! squad makes both squads hand-set; Auto gives a squad back to the auto formation; auto-sort deals
//! the units of the chosen squads into as few squads as hold them (guards first, strongest first,
//! in snake order so each squad gets a front; then the other kinds in the auto formation's order),
//! each arranged by the auto formation.
//!
//! **A commissioned army** (docs/MUSTER.md, section 7: a land army with `Army::commissioned`) has
//! no squads of its own between battles. Whenever its squads are read, one squad is **dealt** from
//! its pool on the plot (its units there that stand in squads, and the units of no body that arrive
//! with it, or hold its record, there): each kind's share of auto-sort's first squad, the units
//! that fought the fewest battles this game turn first ([`Game::unit_fought_this_turn`]), then the
//! healthiest, then the lower id; places left over to the freshest units that fit; arranged by the
//! auto formation. The army keeps one squad record ([`Squad::dealt`]) that the dealt units hold;
//! its other units hold none. The squad commands refuse it ([`SQUADS_DEALT`]).

use std::collections::{BTreeMap, BTreeSet};

use ffh_data::{ActionKind, SpellType, UnitType, ROWS};

use crate::engagement::formation::{kind_pick_order, Side};
use crate::army::ArmyDomain;
use crate::engagement::HitCtx;
use crate::game::Game;
use crate::ids::*;

/// The squad commands' refusal for a commissioned army's squad and units (docs/MUSTER.md,
/// section 7).
pub const SQUADS_DEALT: &str = "A commissioned army's squads are formed at each battle.";

/// Lanes of a squad's grid (and of each side of a battle).
pub const SQUAD_LANES: u8 = 3;
/// Cells of a squad's grid: `row * SQUAD_LANES + lane`, row 0 the front.
pub const SQUAD_CELLS: usize = SQUAD_LANES as usize * ROWS;

/// The body a squad belongs to (module comment).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SquadBody {
    Army(ArmyId),
    Garrison(CityId),
    /// A city's guards (docs/SIEGES.md).
    Guard(CityId),
    Loose,
}

impl SquadBody {
    /// The order of bodies on a plot: armies by id, the garrison, the guards, the loose squads.
    fn rank(self) -> (u8, u32) {
        match self {
            SquadBody::Army(a) => (0, a.0),
            SquadBody::Garrison(c) => (1, c.0),
            SquadBody::Guard(c) => (2, c.0),
            SquadBody::Loose => (3, 0),
        }
    }
}

/// A squad (`Game::squads`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squad {
    pub id: SquadId,
    pub owner: PlayerId,
    pub body: SquadBody,
    /// Hand-set: its units keep their cells. Otherwise Auto: the auto formation arranges it.
    pub hand_set: bool,
    /// The battles it fought (attacking or defending) in game turn `fought_turn`
    /// ([`Game::squad_fought_this_turn`]): the defender fields the squads that fought the fewest.
    pub fought_turn: i32,
    pub fought: i32,
    /// A commissioned army's one squad record (module comment): its units are dealt at each
    /// reading; never hand-set. Removed with the army or its commission.
    pub dealt: bool,
}

/// A squad as it is now on a plot ([`Game::squad_layouts_at`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SquadLayout {
    /// The squad (`None`: a squad the next sync creates).
    pub squad: Option<SquadId>,
    pub owner: PlayerId,
    pub body: SquadBody,
    pub hand_set: bool,
    /// Who stands in each cell (`row * 3 + lane`); a large unit in both of its cells.
    pub cells: [Option<UnitId>; SQUAD_CELLS],
}

impl SquadLayout {
    fn new(owner: PlayerId, squad: Option<SquadId>, body: SquadBody, hand_set: bool) -> SquadLayout {
        SquadLayout { squad, owner, body, hand_set, cells: [None; SQUAD_CELLS] }
    }

    /// Its units, each once with its cell (a large unit's first), in cell order.
    pub fn units(&self) -> Vec<(UnitId, u8)> {
        let mut out: Vec<(UnitId, u8)> = Vec::new();
        for (c, u) in self.cells.iter().enumerate() {
            if let Some(u) = *u {
                if !out.iter().any(|&(x, _)| x == u) {
                    out.push((u, c as u8));
                }
            }
        }
        out
    }

    /// The cell unit `u` stands in (a large unit's first).
    pub fn cell_of(&self, u: UnitId) -> Option<u8> {
        self.cells.iter().position(|&x| x == Some(u)).map(|c| c as u8)
    }

    fn contains(&self, u: UnitId) -> bool {
        self.cells.contains(&Some(u))
    }

    /// Whether `size` cells from `cell` (side by side in one row) are in the grid and free.
    fn fits(&self, cell: u8, size: i32) -> bool {
        let (lane, row) = (cell % SQUAD_LANES, cell / SQUAD_LANES);
        (row as usize) < ROWS && lane as i32 + size <= SQUAD_LANES as i32 && (0..size as u8).all(|k| self.cells[(cell + k) as usize].is_none())
    }

    fn put(&mut self, u: UnitId, cell: u8, size: i32) {
        for k in 0..size as u8 {
            self.cells[(cell + k) as usize] = Some(u);
        }
    }

    /// The first free cell of `row` for a unit of `size` cells: the centre lane first, then the
    /// lower (a large unit: lanes 0-1, then 1-2).
    fn free_in_row(&self, row: usize, size: i32) -> Option<u8> {
        let lanes: &[u8] = if size > 1 { &[0, 1] } else { &[1, 0, 2] };
        lanes.iter().map(|&l| row as u8 * SQUAD_LANES + l).find(|&c| self.fits(c, size))
    }
}

/// A bound summon as its caster's squad shows it ([`Game::squad_summon_cells`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SummonCell {
    pub caster: UnitId,
    pub spell: SpellType,
    pub unit_type: UnitType,
    /// Its cell (a large one's first), `row * SQUAD_LANES + lane`.
    pub cell: u8,
}

/// Where [`Game::squad_move`] puts a unit.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SquadDest {
    /// A cell of this squad.
    Squad(SquadId),
    /// A new squad of its own.
    New,
}

impl Game {
    /// The battles squad `s` fought this game turn.
    pub fn squad_fought_this_turn(&self, s: SquadId) -> i32 {
        match self.squads.get(s) {
            Some(sq) if sq.fought_turn == self.game_turn() => sq.fought,
            _ => 0,
        }
    }

    /// The battles unit `u` fought (attacking or defending, not sitting out) this game turn.
    pub fn unit_fought_this_turn(&self, u: UnitId) -> i32 {
        match self.units.get(u) {
            Some(unit) if unit.fought_turn == self.game_turn() => unit.fought,
            _ => 0,
        }
    }

    /// Counts a battle unit `u` fought this game turn.
    pub fn unit_note_battle(&mut self, u: UnitId) {
        let turn = self.game_turn();
        if let Some(unit) = self.units.get_mut(u) {
            if unit.fought_turn != turn {
                unit.fought_turn = turn;
                unit.fought = 0;
            }
            unit.fought += 1;
        }
    }

    /// Whether army `a`'s squads are dealt at each battle (module comment): a commissioned land
    /// army.
    pub fn army_squads_dealt(&self, a: ArmyId) -> bool {
        self.armies.get(a).is_some_and(|ar| ar.commissioned && ar.domain == ArmyDomain::Land)
    }

    /// The commissioned army a squad of `body` is dealt for, if so.
    fn squad_body_dealt(&self, body: SquadBody) -> Option<ArmyId> {
        match body {
            SquadBody::Army(a) if self.army_squads_dealt(a) => Some(a),
            _ => None,
        }
    }

    /// Whether squad `s` is a commissioned army's record ([`Squad::dealt`]): the squad commands
    /// refuse it.
    pub fn squad_is_dealt(&self, s: SquadId) -> bool {
        self.squads.get(s).is_some_and(|sq| sq.dealt)
    }

    /// The battles a squad of `body` with `units` counts in the defender's rule "who fought least
    /// fights first" (docs/ENGAGEMENTS.md, "Squads"): a commissioned army's dealt squad as its unit
    /// that fought most (docs/MUSTER.md, section 7), another squad its own count, units in no
    /// squad 0.
    pub fn squad_fought_for(&self, squad: Option<SquadId>, body: SquadBody, units: &[UnitId]) -> i32 {
        if self.squad_body_dealt(body).is_some() {
            return units.iter().map(|&u| self.unit_fought_this_turn(u)).max().unwrap_or(0);
        }
        squad.map_or(0, |id| self.squad_fought_this_turn(id))
    }

    /// Counts a battle squad `s` fought (attacking or defending) this game turn.
    pub fn squad_note_battle(&mut self, s: SquadId) {
        let turn = self.game_turn();
        if let Some(sq) = self.squads.get_mut(s) {
            if sq.fought_turn != turn {
                sq.fought_turn = turn;
                sq.fought = 0;
            }
            sq.fought += 1;
        }
    }

    /// The maximum places a squad holds (`ENGAGEMENT_SQUAD_PLACES`).
    pub fn squad_places(&self) -> i32 {
        self.d.defines.engagement_squad_places
    }

    /// The places a squad of `team` holds: `ENGAGEMENT_SQUAD_PLACES_BASE` (3) plus each known
    /// tech's `squad_places_change` (Warfare +1, Military Strategy +1), capped at
    /// `ENGAGEMENT_SQUAD_PLACES` (5). The barbarians hold the maximum (their bands scale by turn).
    pub fn team_squad_places(&self, team: TeamId) -> i32 {
        let max = self.d.defines.engagement_squad_places.max(1);
        if self.team_is_barbarian(team) {
            return max;
        }
        let extra: i32 = self
            .d
            .techs
            .keys()
            .filter(|&t| self.teams[team].has_tech[t])
            .map(|t| self.d.techs[t].squad_places_change)
            .sum();
        (self.d.defines.engagement_squad_places_base + extra).clamp(1, max)
    }

    /// The places a squad of player `p` holds ([`Game::team_squad_places`]).
    pub fn player_squad_places(&self, p: PlayerId) -> i32 {
        self.team_squad_places(self.players[p].team)
    }

    /// Whether unit `u` stands in squads: a living land unit that fights, on land and not carried,
    /// not a summon called into a battle.
    pub fn unit_in_squads(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        if unit.battle_summon || unit.transport_unit.is_some() || !self.unit_engages_on_land(u) || !self.unit_can_fight(u) {
            return false;
        }
        self.unit_plot_opt(u).is_some_and(|p| !self.plot_is_water(p))
    }

    /// The body unit `u` belongs to: its army, its garrison, its city's guards, or none.
    pub fn unit_squad_body(&self, u: UnitId) -> SquadBody {
        if let Some(c) = self.unit_guard_city(u) {
            return SquadBody::Guard(c);
        }
        if let Some(a) = self.units[u].army.filter(|&a| self.armies.contains(a)) {
            return SquadBody::Army(a);
        }
        match self.unit_garrison_city(u) {
            Some(c) => SquadBody::Garrison(c),
            None => SquadBody::Loose,
        }
    }

    /// Whether a squad of `body` on `plot` may hold unit `u` (module comment).
    fn squad_body_accepts(&self, body: SquadBody, u: UnitId, plot: PlotIdx) -> bool {
        let own = self.unit_squad_body(u);
        if own != SquadBody::Loose {
            return body == own;
        }
        let owner = self.units[u].owner;
        match body {
            SquadBody::Loose => true,
            SquadBody::Army(a) => self.armies.contains(a) && self.armies[a].owner == owner && self.army_plot(a) == Some(plot),
            SquadBody::Garrison(c) => self.cities.contains(c) && self.cities[c].owner == owner && self.city_plot(c) == plot,
            // Only the city's guards stand in its guard squad.
            SquadBody::Guard(_) => false,
        }
    }

    /// The cells unit `u` fills in a squad: 2 for a large unit.
    fn squad_size(&self, u: UnitId) -> i32 {
        1 + self.d.units[self.units[u].unit_type].large as i32
    }

    /// Where the bound summons of layout `l`'s casters stand in it (docs/ENGAGEMENTS.md,
    /// "Summons"), as its battles call them: those not lost this turn, the strongest first (then
    /// their casters' cells), each in a free cell of the rows of its rank order, the lanes nearest
    /// its caster's first (then the lower). A summon with no free cell is not shown.
    pub fn squad_summon_cells(&self, l: &SquadLayout) -> Vec<SummonCell> {
        let mut wants: Vec<(UnitId, u8, SpellType)> = Vec::new();
        for (u, c) in l.units() {
            if self.units.contains(u) {
                for s in self.unit_battle_summons(u) {
                    wants.push((u, c, s));
                }
            }
        }
        wants.sort_by_key(|&(_, c, s)| (std::cmp::Reverse(self.d.battle_summon_strength(s)), c));
        let mut grid = l.clone();
        let mut out = Vec::new();
        for (caster, c, spell) in wants {
            let Some(ty) = self.d.spells[spell].create_unit_type else { continue };
            let size = 1 + self.d.units[ty].large as i32;
            let near = c % SQUAD_LANES;
            let mut lanes: Vec<u8> = (0..SQUAD_LANES).collect();
            lanes.sort_by_key(|&x| ((x as i32 - near as i32).abs(), x));
            let cell = self.d.engage_row_order(ty).iter().map(|&r| r.min(ROWS - 1) as u8).flat_map(|r| lanes.iter().map(move |&x| r * SQUAD_LANES + x)).find(|&cell| grid.fits(cell, size));
            let Some(cell) = cell else { continue };
            grid.put(caster, cell, size);
            out.push(SummonCell { caster, spell, unit_type: ty, cell });
        }
        out
    }

    /// The places unit `u` takes in a squad of player `p`'s size: its own cells and the places
    /// its battle summons will fill ([`Game::unit_summon_places`]: a summon stands in its caster's
    /// squad, docs/ENGAGEMENTS.md "Summons"), at most the squad's places (a caster always fits on
    /// its own). The cells it fills on the grid are its own ([`Game::squad_size`]).
    pub fn unit_squad_place_cost(&self, u: UnitId) -> i32 {
        let own = self.squad_size(u);
        let cap = self.player_squad_places(self.units[u].owner);
        (own + self.unit_summon_places(u)).min(cap.max(own))
    }

    /// The places the units of `layout` take (their summons' places too).
    fn squad_layout_places(&self, layout: &SquadLayout) -> i32 {
        layout.units().iter().map(|&(u, _)| self.unit_squad_place_cost(u)).sum()
    }

    /// The auto formation of `units` as a squad (the rules' auto formation, as a defender, its
    /// strength order by each unit's attack rating: cheap, and the same on every plot), in cells.
    fn squad_auto_cells(&self, layout: &mut SquadLayout, units: &[UnitId], _plot: PlotIdx) {
        layout.cells = [None; SQUAD_CELLS];
        let slots = self.engage_squad_slots_of(layout.owner);
        let placed = self.engage_auto_formation_by(units, Side::Defender, &slots, |u| self.unit_attack_rating(u) as i64);
        for p in placed {
            let size = self.squad_size(p.unit);
            layout.put(p.unit, p.row * SQUAD_LANES + p.lane, size);
        }
        // A unit the formation left out (none fit: never with 9 cells for 5 places) takes any
        // free cell.
        for &u in units {
            if !layout.contains(u) {
                let size = self.squad_size(u);
                if let Some(c) = (0..ROWS).find_map(|r| layout.free_in_row(r, size)) {
                    layout.put(u, c, size);
                }
            }
        }
    }

    /// Player `p`'s squads on `plot` as they are now (module comment, "The layout"), in order:
    /// armies by id, the garrison, the loose squads, each body's squads by id, new squads last
    /// within their body. Only units that stand in squads ([`Game::unit_in_squads`]) are in them.
    pub fn squad_layouts_at(&self, p: PlayerId, plot: PlotIdx) -> Vec<SquadLayout> {
        self.squad_layouts_among(p, plot, None)
    }

    /// [`Game::squad_layouts_at`]; with `eligible`, a commissioned army's squad is dealt only from
    /// its units in that list (those that can fight a battle). Other bodies' layouts are the same.
    pub fn squad_layouts_among(&self, p: PlayerId, plot: PlotIdx, eligible: Option<&[UnitId]>) -> Vec<SquadLayout> {
        self.squad_layouts_dealt(p, plot, eligible).0
    }

    /// [`Game::squad_layouts_among`] and the commissioned armies' reserves: the units of their
    /// pools (in `eligible`, if given) that were not dealt, each with its army.
    pub(crate) fn squad_layouts_dealt(&self, p: PlayerId, plot: PlotIdx, eligible: Option<&[UnitId]>) -> (Vec<SquadLayout>, Vec<(UnitId, ArmyId)>) {
        let mut units: Vec<UnitId> = self.map.plots[plot].units.iter().copied().filter(|&u| self.units.contains(u) && self.units[u].owner == p && self.unit_in_squads(u)).collect();
        units.sort();
        let cap = self.player_squad_places(p);
        // The units each valid squad keeps.
        let mut by_squad: BTreeMap<SquadId, Vec<UnitId>> = BTreeMap::new();
        let mut arriving: Vec<UnitId> = Vec::new();
        // The commissioned armies' pools and the record each holds (the lowest id held).
        let mut pools: BTreeMap<ArmyId, Vec<UnitId>> = BTreeMap::new();
        let mut records: BTreeMap<ArmyId, SquadId> = BTreeMap::new();
        for &u in &units {
            let stored = self.units[u].squad.filter(|&s| self.squads.contains(s) && self.squads[s].owner == p);
            let note = |records: &mut BTreeMap<ArmyId, SquadId>, a: ArmyId| {
                if let Some(s) = stored.filter(|&s| self.squads[s].dealt && self.squads[s].body == SquadBody::Army(a)) {
                    let r = records.entry(a).or_insert(s);
                    *r = (*r).min(s);
                }
            };
            // A commissioned army's own units: its pool (their stored cells are not read).
            if let Some(a) = self.squad_body_dealt(self.unit_squad_body(u)) {
                pools.entry(a).or_default().push(u);
                note(&mut records, a);
                continue;
            }
            let Some(s) = stored else {
                arriving.push(u);
                continue;
            };
            let body = self.squads[s].body;
            let accepts = self.squad_body_accepts(body, u, plot);
            match self.squad_body_dealt(body) {
                // A unit of no body that holds a squad of a commissioned army on this plot stays
                // in its pool.
                Some(a) if accepts => {
                    pools.entry(a).or_default().push(u);
                    note(&mut records, a);
                }
                Some(_) => arriving.push(u),
                // (The record of an army no longer commissioned holds nobody: its units arrive.)
                None if accepts && !self.squads[s].dealt => by_squad.entry(s).or_default().push(u),
                None => arriving.push(u),
            }
        }
        let mut layouts: Vec<SquadLayout> = Vec::new();
        let mut order: Vec<SquadId> = by_squad.keys().copied().collect();
        order.sort_by_key(|&s| (self.squads[s].body.rank(), s));
        for s in order {
            let sq = &self.squads[s];
            let mut layout = SquadLayout::new(p, Some(s), sq.body, sq.hand_set);
            let mut kept: Vec<UnitId> = Vec::new();
            let mut places = 0;
            for &u in &by_squad[&s] {
                let size = self.squad_size(u);
                let cost = self.unit_squad_place_cost(u);
                if places + cost > cap {
                    arriving.push(u);
                    continue;
                }
                if sq.hand_set {
                    let cell = self.units[u].squad_cell;
                    if !layout.fits(cell, size) {
                        arriving.push(u);
                        continue;
                    }
                    layout.put(u, cell, size);
                }
                places += cost;
                kept.push(u);
            }
            if !sq.hand_set {
                self.squad_auto_cells(&mut layout, &kept, plot);
            }
            layouts.push(layout);
        }
        // Each commissioned army's squad, in the bodies' order (dealt below).
        for &a in pools.keys() {
            let body = SquadBody::Army(a);
            let at = layouts.iter().position(|l| l.body.rank() > body.rank()).unwrap_or(layouts.len());
            layouts.insert(at, SquadLayout::new(p, records.get(&a).copied(), body, false));
        }
        arriving.sort();
        for u in arriving {
            self.squad_arrive(&mut layouts, u, plot, &mut pools, cap);
        }
        // The deal.
        let mut reserve: Vec<(UnitId, ArmyId)> = Vec::new();
        for l in layouts.iter_mut() {
            let Some(a) = self.squad_body_dealt(l.body).filter(|a| pools.contains_key(a)) else { continue };
            let mut pool = pools[&a].clone();
            if let Some(e) = eligible {
                pool.retain(|u| e.contains(u));
            }
            pool.sort();
            let dealt = self.squad_deal(&pool, cap);
            reserve.extend(pool.iter().filter(|u| !dealt.contains(u)).map(|&u| (u, a)));
            self.squad_auto_cells(l, &dealt, plot);
        }
        // (Only a dealt squad with no unit to deal is empty.)
        layouts.retain(|l| l.cells.iter().any(|c| c.is_some()));
        (layouts, reserve)
    }

    /// The battle squad dealt from `pool`, a commissioned army's units (module comment;
    /// docs/MUSTER.md, section 7): pure, no RNG.
    fn squad_deal(&self, pool: &[UnitId], cap: i32) -> Vec<UnitId> {
        // 1. Keyed as auto-sort keys, each kind by battles fought this turn, damage, id.
        let mut keyed: Vec<((bool, i32), (i32, i32, UnitId))> =
            pool.iter().map(|&u| (self.squad_kind_class(u), (self.unit_fought_this_turn(u), self.units[u].damage, u))).collect();
        keyed.sort();
        // 2. Auto-sort's snake dealing: the first squad's share of each kind.
        let places: i32 = pool.iter().map(|&u| self.unit_squad_place_cost(u)).sum();
        let k = ((places + cap - 1) / cap).max(1) as usize;
        let order: Vec<UnitId> = keyed.iter().map(|&(_, (_, _, u))| u).collect();
        let bins = self.squad_snake_bins(&order, k, cap);
        let mut share: BTreeMap<(bool, i32), i32> = BTreeMap::new();
        for &u in bins.first().map_or(&[][..], |b| &b[..]) {
            *share.entry(self.squad_kind_class(u)).or_insert(0) += 1;
        }
        // 3. Each kind's share, the freshest first, while the places last.
        let mut taken: Vec<UnitId> = Vec::new();
        let mut used = 0;
        for &(class, (_, _, u)) in &keyed {
            let size = self.unit_squad_place_cost(u);
            match share.get_mut(&class) {
                Some(left) if *left > 0 && used + size <= cap => {
                    *left -= 1;
                    used += size;
                    taken.push(u);
                }
                _ => {}
            }
        }
        // 4. Places left over: the freshest units that fit.
        let mut rest: Vec<(i32, i32, UnitId)> = keyed.iter().map(|&(_, f)| f).filter(|f| !taken.contains(&f.2)).collect();
        rest.sort();
        for (_, _, u) in rest {
            let size = self.unit_squad_place_cost(u);
            if used + size <= cap {
                used += size;
                taken.push(u);
            }
        }
        taken
    }

    /// Unit `u`'s class in auto-sort's order: guards first, then the auto formation's order of
    /// kinds.
    fn squad_kind_class(&self, u: UnitId) -> (bool, i32) {
        let kind = self.unit_engage_kind(u);
        let guard = matches!(kind, ActionKind::Strike | ActionKind::Charge);
        (!guard, kind_pick_order(kind, self.unit_engage_anti_flank(u)))
    }

    /// `order` dealt into `k` bins in snake order (auto-sort's dealing), each to its room (`cap`);
    /// a large unit that fits nowhere whole is a bin of its own.
    fn squad_snake_bins(&self, order: &[UnitId], k: usize, cap: i32) -> Vec<Vec<UnitId>> {
        let mut bins: Vec<Vec<UnitId>> = vec![Vec::new(); k];
        let mut fill = vec![0i32; k];
        let (mut i, mut dir) = (0usize, 1i32);
        for &u in order {
            let size = self.unit_squad_place_cost(u);
            // The next bin in snake order with room (there is always one: k bins hold them).
            let mut tries = 0;
            while fill[i] + size > cap && tries < 2 * k {
                (i, dir) = snake_step(i, dir, k);
                tries += 1;
            }
            if fill[i] + size > cap {
                // A large unit that fits nowhere whole: a squad of its own.
                bins.push(vec![u]);
                fill.push(size);
                continue;
            }
            bins[i].push(u);
            fill[i] += size;
            (i, dir) = snake_step(i, dir, k);
        }
        bins
    }

    /// Unit `u` joins `layouts` by the arrival rule (module comment); a unit of no body joins the
    /// pool of the first commissioned army (in `pools`) it reaches in the bodies' order.
    fn squad_arrive(&self, layouts: &mut Vec<SquadLayout>, u: UnitId, plot: PlotIdx, pools: &mut BTreeMap<ArmyId, Vec<UnitId>>, cap: i32) {
        let size = self.squad_size(u);
        let cost = self.unit_squad_place_cost(u);
        let best = self.unit_engage_row_order(u)[0].min(ROWS - 1);
        for i in 0..layouts.len() {
            let l = &layouts[i];
            if let Some(a) = self.squad_body_dealt(l.body).filter(|a| pools.contains_key(a)) {
                // A commissioned army has no room limit.
                if self.unit_squad_body(u) == SquadBody::Loose && self.squad_body_accepts(l.body, u, plot) {
                    pools.get_mut(&a).expect("its pool").push(u);
                    return;
                }
                continue;
            }
            if !self.squad_body_accepts(l.body, u, plot) || self.squad_layout_places(l) + cost > cap {
                continue;
            }
            // A city's guards stand in one squad (docs/SIEGES.md): one arrives in any free cell of
            // its guard squad (an Auto squad, which the auto formation arranges).
            let any_row = matches!(l.body, SquadBody::Guard(_)) && !l.hand_set;
            let Some(cell) = l.free_in_row(best, size).or_else(|| if any_row { (0..ROWS).find_map(|r| l.free_in_row(r, size)) } else { None }) else { continue };
            if l.hand_set {
                layouts[i].put(u, cell, size);
            } else {
                let mut members: Vec<UnitId> = layouts[i].units().into_iter().map(|(x, _)| x).collect();
                members.push(u);
                self.squad_auto_cells(&mut layouts[i], &members, plot);
            }
            return;
        }
        let body = self.unit_squad_body(u);
        let mut layout = SquadLayout::new(self.units[u].owner, None, body, false);
        self.squad_auto_cells(&mut layout, &[u], plot);
        // After the last squad of its body (or of a body before it).
        let at = layouts.iter().rposition(|l| l.body.rank() <= body.rank()).map_or(0, |i| i + 1);
        layouts.insert(at, layout);
    }

    /// The squad numbers within their body on `plot` (1-based, the order of
    /// [`Game::squad_layouts_at`]), for the views: `(squad, number)`.
    pub fn squad_numbers(layouts: &[SquadLayout]) -> Vec<u32> {
        let mut out = Vec::with_capacity(layouts.len());
        for (i, l) in layouts.iter().enumerate() {
            let n = layouts[..i].iter().filter(|x| x.body == l.body).count() as u32 + 1;
            out.push(n);
        }
        out
    }

    /// Settles player `p`'s squads (module comment, "The sync").
    pub fn player_squad_sync(&mut self, p: PlayerId) {
        // A squad whose units all left its body for one other body, on one plot, moves there.
        let mut members: BTreeMap<SquadId, Vec<UnitId>> = BTreeMap::new();
        for &u in &self.players[p].units {
            if let Some(s) = self.units[u].squad.filter(|&s| self.squads.contains(s) && self.squads[s].owner == p) {
                if self.unit_in_squads(u) {
                    members.entry(s).or_default().push(u);
                }
            }
        }
        for (&s, us) in &members {
            // (A commissioned army's record goes with its army.)
            if self.squads[s].dealt {
                continue;
            }
            // A lone unit of an Auto squad arrives in its new body like any other unit.
            if us.len() < 2 && !self.squads[s].hand_set {
                continue;
            }
            let body = self.squads[s].body;
            let plot = self.unit_plot_opt(us[0]);
            if us.iter().any(|&u| plot.is_some_and(|pl| self.unit_plot_opt(u) == Some(pl) && self.squad_body_accepts(body, u, pl))) {
                continue;
            }
            let new = self.unit_squad_body(us[0]);
            if us.iter().all(|&u| self.unit_squad_body(u) == new && self.unit_plot_opt(u) == plot) {
                self.squads[s].body = new;
            }
        }
        let plots: BTreeSet<PlotIdx> = self.players[p].units.iter().filter(|&&u| self.unit_in_squads(u)).filter_map(|&u| self.unit_plot_opt(u)).collect();
        let mut used: BTreeSet<SquadId> = BTreeSet::new();
        for plot in plots {
            let (layouts, reserve) = self.squad_layouts_dealt(p, plot, None);
            let mut records: BTreeMap<ArmyId, SquadId> = BTreeMap::new();
            for l in layouts {
                let dealt = self.squad_body_dealt(l.body);
                let id = match l.squad {
                    Some(s) if !used.contains(&s) => s,
                    _ => self.squads.insert_with(|id| Squad { id, owner: p, body: l.body, hand_set: l.hand_set, fought_turn: -1, fought: 0, dealt: dealt.is_some() }),
                };
                used.insert(id);
                if let Some(a) = dealt {
                    records.insert(a, id);
                }
                for (u, cell) in l.units() {
                    self.units[u].squad = Some(id);
                    self.units[u].squad_cell = cell;
                }
            }
            // A commissioned army's reserve: its own units hold no squad; a unit of no body in its
            // pool keeps the record (so it stays in that pool).
            for (u, a) in reserve {
                self.units[u].squad = if self.unit_squad_body(u) == SquadBody::Loose { records.get(&a).copied() } else { None };
                self.units[u].squad_cell = 0;
            }
        }
        // Units that stand in no squad now (at sea, carried, lost their strength) keep a squad of
        // the plot they left only while it lives; units on land that cannot fight hold none.
        for u in self.players[p].units.clone() {
            if self.units[u].squad.is_some() && !self.unit_in_squads(u) && self.units[u].transport_unit.is_none() {
                self.units[u].squad = None;
            }
        }
        let held: BTreeSet<SquadId> = self.players[p].units.iter().filter_map(|&u| self.units[u].squad).collect();
        let gone: Vec<SquadId> = self.squads.iter().filter(|(s, sq)| sq.owner == p && !used.contains(s) && !held.contains(s)).map(|(s, _)| s).collect();
        for s in gone {
            self.squads.remove(s);
        }
    }

    /// The plot and layouts of player `p`'s squad `s` (after a sync), or an error the UI shows.
    fn squad_find(&self, p: PlayerId, s: SquadId) -> Result<(PlotIdx, Vec<SquadLayout>, usize), &'static str> {
        if !self.squads.contains(s) || self.squads[s].owner != p {
            return Err("no such squad");
        }
        let u = self.players[p].units.iter().copied().find(|&u| self.units[u].squad == Some(s) && self.unit_in_squads(u)).ok_or("the squad has no units")?;
        let plot = self.unit_plot_opt(u).ok_or("the squad has no units")?;
        let layouts = self.squad_layouts_at(p, plot);
        let i = layouts.iter().position(|l| l.squad == Some(s)).ok_or("the squad has no units")?;
        Ok((plot, layouts, i))
    }

    /// Moves player `p`'s unit `u` to `cell` (`row * 3 + lane`; a large unit's first) of `dest`
    /// (module comment, "Commands"); `None`: the first free cell of its best row there (the
    /// centre lane first), else of its other rows in its rank order. Both squads become hand-set.
    pub fn squad_move(&mut self, p: PlayerId, u: UnitId, dest: SquadDest, cell: Option<u8>) -> Result<(), &'static str> {
        if !self.units.contains(u) || self.units[u].owner != p || !self.unit_in_squads(u) {
            return Err("that unit stands in no squad");
        }
        if self.unit_is_city_guard(u) {
            return Err("a guard stays in its city's guard squad");
        }
        if let SquadDest::Squad(s) = dest {
            if self.squads.get(s).is_some_and(|sq| matches!(sq.body, SquadBody::Guard(_))) {
                return Err("only the city's guards stand in its guard squad");
            }
        }
        if self.squad_body_dealt(self.unit_squad_body(u)).is_some() || matches!(dest, SquadDest::Squad(s) if self.squad_is_dealt(s)) {
            return Err(SQUADS_DEALT);
        }
        let size = self.squad_size(u);
        let cell = match (cell, dest) {
            (Some(c), _) => c,
            (None, SquadDest::New) => {
                let best = self.unit_engage_row_order(u)[0].min(ROWS - 1);
                SquadLayout::new(p, None, SquadBody::Loose, true).free_in_row(best, size).unwrap_or(0)
            }
            (None, SquadDest::Squad(s)) => {
                let (_, layouts, i) = self.squad_find(p, s)?;
                let order = self.unit_engage_row_order(u);
                order.iter().find_map(|&r| layouts[i].free_in_row(r.min(ROWS - 1), size)).ok_or("that squad is full")?
            }
        };
        if cell as usize >= SQUAD_CELLS || (cell % SQUAD_LANES) as i32 + size > SQUAD_LANES as i32 {
            return Err("that cell is outside the squad");
        }
        self.player_squad_sync(p);
        let from = self.units[u].squad.ok_or("that unit stands in no squad")?;
        // (A unit of no body dealt with a commissioned army.)
        if self.squad_is_dealt(from) {
            return Err(SQUADS_DEALT);
        }
        let from_cell = self.units[u].squad_cell;
        let plot = self.unit_plot_opt(u).ok_or("that unit stands in no squad")?;
        match dest {
            SquadDest::New => {
                let body = self.unit_squad_body(u);
                let alone = self.players[p].units.iter().filter(|&&x| self.units[x].squad == Some(from)).count() <= 1;
                if alone {
                    return Err("that unit is already a squad of its own");
                }
                let id = self.squads.insert_with(|id| Squad { id, owner: p, body, hand_set: true, fought_turn: -1, fought: 0, dealt: false });
                self.units[u].squad = Some(id);
                self.units[u].squad_cell = cell;
                self.squads[from].hand_set = true;
            }
            SquadDest::Squad(s) => {
                let (at, layouts, i) = self.squad_find(p, s)?;
                if at != plot {
                    return Err("that squad is on another plot");
                }
                let target = &layouts[i];
                if !self.squad_body_accepts(target.body, u, plot) {
                    // A drop on another body's squad moves the unit to that body (the army
                    // commands' join and garrison), into the squad's free cell.
                    let body = target.body;
                    if matches!(body, SquadBody::Loose | SquadBody::Guard(_)) {
                        return Err("that unit cannot join that squad");
                    }
                    if (0..size as u8).any(|k| target.cells[(cell + k) as usize].is_some()) {
                        return Err("there is no room in that cell");
                    }
                    if self.squad_layout_places(target) + self.unit_squad_place_cost(u) > self.player_squad_places(p) {
                        return Err("that squad is full");
                    }
                    self.squad_rehome(p, u, body)?;
                    return self.squad_move(p, u, SquadDest::Squad(s), Some(cell));
                }
                let mut occupants: Vec<UnitId> = (0..size as u8).filter_map(|k| target.cells[(cell + k) as usize]).filter(|&x| x != u).collect();
                occupants.dedup();
                match occupants.as_slice() {
                    [] => {
                        if s != from && self.squad_layout_places(target) + self.unit_squad_place_cost(u) > self.player_squad_places(p) {
                            return Err("that squad is full");
                        }
                    }
                    &[o] => {
                        let fits = self.squad_size(o) == size && target.cell_of(o) == Some(cell) && self.squad_body_accepts(self.squads[from].body, o, plot);
                        if !fits {
                            return Err("there is no room in that cell");
                        }
                        // A swap between two squads keeps each within its places (a caster takes
                        // its summons' places too).
                        if s != from {
                            let (cu, co) = (self.unit_squad_place_cost(u), self.unit_squad_place_cost(o));
                            let source = layouts.iter().find(|l| l.squad == Some(from)).map_or(0, |l| self.squad_layout_places(l));
                            let cap = self.player_squad_places(p);
                            if self.squad_layout_places(target) - co + cu > cap || source - cu + co > cap {
                                return Err("that squad is full");
                            }
                        }
                        self.units[o].squad = Some(from);
                        self.units[o].squad_cell = from_cell;
                    }
                    _ => return Err("there is no room in that cell"),
                }
                self.units[u].squad = Some(s);
                self.units[u].squad_cell = cell;
                self.squads[from].hand_set = true;
                self.squads[s].hand_set = true;
            }
        }
        self.player_squad_sync(p);
        Ok(())
    }

    /// Moves army unit `u` of player `p` into `body` (an army or the garrison of the city) on its
    /// plot, as the army commands do; nothing changes when they refuse.
    pub fn squad_rehome(&mut self, p: PlayerId, u: UnitId, body: SquadBody) -> Result<(), &'static str> {
        self.squad_rehome_check(p, u, body)?;
        match body {
            SquadBody::Army(a) => self.army_join(p, &[u], a)?,
            SquadBody::Garrison(_) => self.army_to_garrison(p, &[u])?,
            SquadBody::Guard(_) | SquadBody::Loose => return Err("that unit cannot join that squad"),
        }
        if self.unit_squad_body(u) == body {
            Ok(())
        } else {
            Err("that unit cannot join that squad")
        }
    }

    /// Why unit `u` of player `p` cannot move into `body` on its plot, if so (what
    /// [`Game::squad_rehome`] checks first).
    pub fn squad_rehome_check(&self, p: PlayerId, u: UnitId, body: SquadBody) -> Result<(), &'static str> {
        if self.units.contains(u) && self.unit_is_city_guard(u) {
            return Err("a guard stays in its city's guard squad");
        }
        let plot = self.army_units_plot(p, &[u])?;
        match body {
            SquadBody::Army(a) => {
                if !self.armies.contains(a) || self.armies[a].owner != p {
                    return Err("no such army");
                }
                if self.army_plot(a) != Some(plot) {
                    return Err("the army is not on their plot");
                }
                if self.unit_army_domain(u) != Some(self.armies[a].domain) {
                    return Err("ships serve in fleets, land units in armies");
                }
                Ok(())
            }
            SquadBody::Garrison(c) => {
                if self.unit_army_domain(u) == Some(ArmyDomain::Sea) {
                    return Err("ships have no garrison: disband the fleet in port");
                }
                if !self.cities.contains(c) || self.cities[c].owner != p || self.city_plot(c) != plot {
                    return Err("not in one of your cities");
                }
                Ok(())
            }
            SquadBody::Guard(_) | SquadBody::Loose => Err("that unit cannot join that squad"),
        }
    }

    /// Gives player `p`'s squad `s` back to the auto formation.
    pub fn squad_set_auto(&mut self, p: PlayerId, s: SquadId) -> Result<(), &'static str> {
        if !self.squads.contains(s) || self.squads[s].owner != p {
            return Err("no such squad");
        }
        if self.squad_is_dealt(s) {
            return Err(SQUADS_DEALT);
        }
        self.squads[s].hand_set = false;
        self.player_squad_sync(p);
        Ok(())
    }

    /// Auto-sort (module comment, "Commands"): the units of player `p`'s squads `list` (on one
    /// plot), each body's apart, dealt into as few squads as hold them, all Auto.
    pub fn squad_auto_sort(&mut self, p: PlayerId, list: &[SquadId]) -> Result<(), &'static str> {
        if list.is_empty() {
            return Err("no squads chosen");
        }
        if list.iter().any(|&s| self.squad_is_dealt(s)) {
            return Err(SQUADS_DEALT);
        }
        self.player_squad_sync(p);
        if list.iter().any(|&s| self.squad_is_dealt(s)) {
            return Err(SQUADS_DEALT);
        }
        let (plot, layouts, _) = self.squad_find(p, list[0])?;
        let mut chosen: Vec<&SquadLayout> = Vec::new();
        for &s in list {
            match layouts.iter().find(|l| l.squad == Some(s)) {
                Some(l) => {
                    if !chosen.iter().any(|c| c.squad == Some(s)) {
                        chosen.push(l);
                    }
                }
                None => return Err("the squads must stand on one plot"),
            }
        }
        // A guard squad is always Auto and keeps its guards: it is left as it is.
        let bodies: BTreeSet<SquadBody> = chosen.iter().map(|l| l.body).filter(|b| !matches!(b, SquadBody::Guard(_))).collect();
        let cap = self.player_squad_places(p);
        let ctx = HitCtx::at(plot);
        let mut assign: Vec<(SquadId, Vec<UnitId>)> = Vec::new();
        for body in bodies {
            let mut ids: Vec<SquadId> = chosen.iter().filter(|l| l.body == body).filter_map(|l| l.squad).collect();
            ids.sort();
            let pool: Vec<UnitId> = chosen.iter().filter(|l| l.body == body).flat_map(|l| l.units().into_iter().map(|(u, _)| u)).collect();
            let places: i32 = pool.iter().map(|&u| self.unit_squad_place_cost(u)).sum();
            let k = ((places + cap - 1) / cap).max(1) as usize;
            let mut keyed: Vec<((bool, i32), i64, UnitId)> = pool.iter().map(|&u| (self.squad_kind_class(u), -(self.engage_a_alone(u, Side::Defender, &ctx) as i64), u)).collect();
            keyed.sort();
            let order: Vec<UnitId> = keyed.iter().map(|&(_, _, u)| u).collect();
            let bins = self.squad_snake_bins(&order, k, cap);
            for (j, bin) in bins.into_iter().enumerate() {
                let id = match ids.get(j) {
                    Some(&s) => s,
                    None => self.squads.insert_with(|id| Squad { id, owner: p, body, hand_set: false, fought_turn: -1, fought: 0, dealt: false }),
                };
                assign.push((id, bin));
            }
        }
        for (id, bin) in assign {
            self.squads[id].hand_set = false;
            let mut layout = SquadLayout::new(p, Some(id), self.squads[id].body, false);
            self.squad_auto_cells(&mut layout, &bin, plot);
            for (u, cell) in layout.units() {
                self.units[u].squad = Some(id);
                self.units[u].squad_cell = cell;
            }
        }
        self.player_squad_sync(p);
        Ok(())
    }

    /// The bodies (each with its plot) of player `p` whose squads could be fewer: more squads than
    /// `ceil(places / player_squad_places(p))` (units that arrived formed squads of one; the AI
    /// auto-sorts those). Reads the layouts only.
    pub fn squad_bodies_to_sort(&self, p: PlayerId) -> Vec<(PlotIdx, SquadBody)> {
        let plots: BTreeSet<PlotIdx> = self.players[p].units.iter().filter(|&&u| self.unit_in_squads(u)).filter_map(|&u| self.unit_plot_opt(u)).collect();
        let cap = self.player_squad_places(p);
        let mut out = Vec::new();
        for plot in plots {
            let layouts = self.squad_layouts_at(p, plot);
            if layouts.len() < 2 {
                continue;
            }
            let bodies: BTreeSet<SquadBody> = layouts.iter().map(|l| l.body).filter(|&b| !matches!(b, SquadBody::Guard(_)) && self.squad_body_dealt(b).is_none()).collect();
            for body in bodies {
                let of: Vec<&SquadLayout> = layouts.iter().filter(|l| l.body == body).collect();
                let places: i32 = of.iter().map(|l| self.squad_layout_places(l)).sum();
                if of.len() as i32 > (places + cap - 1) / cap {
                    out.push((plot, body));
                }
            }
        }
        out
    }

    /// Auto-sorts every squad of body `body` of player `p` on `plot` (after a sync).
    pub fn squad_auto_sort_body(&mut self, p: PlayerId, plot: PlotIdx, body: SquadBody) -> Result<(), &'static str> {
        self.player_squad_sync(p);
        let ids: Vec<SquadId> = self.squad_layouts_at(p, plot).iter().filter(|l| l.body == body).filter_map(|l| l.squad).collect();
        self.squad_auto_sort(p, &ids)
    }
}

/// One step of a snake order over `k` bins (0, 1, .., k-1, k-1, .., 0, 0, ..).
fn snake_step(i: usize, dir: i32, k: usize) -> (usize, i32) {
    let next = i as i32 + dir;
    if next >= k as i32 {
        (k - 1, -1)
    } else if next < 0 {
        (0, 1)
    } else {
        (next as usize, dir)
    }
}
