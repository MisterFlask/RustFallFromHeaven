//! City guards (docs/SIEGES.md; the owner's decisions, 2026-11-30 and 2026-12-06): every city has
//! a squad of guards, real units of a type set by its wall building, that never leave it.
//!
//! - **Their type** ([`Game::city_guard_type`]): the highest-ranked (`UnitInfo::city_guard`) of the
//!   default guard type (rank 1, found at load) and the `guard_unit` of each building the city has.
//! - **Founding** ([`Game::city_fill_guards`]): a city that is founded (no change of owner) starts
//!   with its full squad ([`Game::city_guard_cap`]), whole.
//! - **A change of owner** ([`Game::city_guards_after_owner_change`], [`OwnerChange`]): the old
//!   owner's guards are removed without any kill effect ([`Game::city_remove_guards`],
//!   [`Game::unit_remove_quietly`]) and the new owner's city gets its squad of its type at once:
//!   after a conquest the full squad at `GUARD_CONQUEST_HP_PERCENT` of their HP; after a flip (a
//!   culture revolt, a spell, a vote, a new civilization) the full squad whole, its muster at 0;
//!   after a hand-over (a gift, a deal, a liberation, a vassal's transfer or formation, a
//!   capitulation, a crusade's dissolution, any hand-over at a capture) the old squad as it stood,
//!   each guard keeping its damage, and its muster progress ([`OldSquad`]): a hand-over makes no
//!   guard and heals none. Razing and a player's death remove the guards the same way.
//! - **Muster** (the city's turn, [`Game::city_do_guards`]): a city short of guards that is not
//!   occupied and not besieged (a besieged port with its harbour open: at `PORT_SIEGE_HEAL_PERCENT`
//!   of the rate) adds `GUARD_MUSTER_PERCENT` plus its buildings' `guard_muster_change` to
//!   `City::guard_muster`; each 100 is one guard of its type, created at `GUARD_MUSTER_HP_PERCENT`
//!   of its HP. A full squad has 0. Guards heal by the usual rule (`unit_heal_rate`: none while
//!   their city is besieged).
//! - **Type change** ([`Game::city_sync_guard_type`]): the living guards become the city's type,
//!   each keeping its damage, at once when the city is not besieged, else at its first turn that
//!   is not. No upgrade: it costs nothing.
//! - Guards are created by the rules only (never trained), with `UNITAI_CITY_DEFENSE`, in one
//!   selection group of their own, asleep, on the city's plot, without a move's effects there
//!   (`unit_set_xy`: no unit pushed out or captured, no city taken).

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// Why a city's muster adds nothing this turn ([`Game::city_guard_muster`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusterStop {
    /// Its squad is full.
    Full,
    /// It is in occupation.
    Occupation,
    /// It is besieged and its harbour is not open.
    Besieged,
}

/// How a city changed owner, for its new owner's guard squad (docs/SIEGES.md, "A change of
/// owner"; the owner's decision, 2026-12-06, and the hand-over's default). `player_acquire_city`
/// names a conquest or a flip from its `conquest` flag; the hand-overs name
/// [`OwnerChange::HandOver`] themselves (`player_acquire_city_as`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerChange {
    /// Taken by military action: the full squad at `GUARD_CONQUEST_HP_PERCENT` of their HP.
    Conquest,
    /// Passed on by its owner or by the rules that hold it (a gift, a deal's city, a liberation,
    /// a master's transfer to its vassal, a vassal formed of one's own cities, a capitulation
    /// into a puppet, a crusade's dissolution or a loan general's spoils, and every hand-over at
    /// a capture): the old squad as it stood ([`OldSquad`]).
    HandOver,
    /// Changed sides by culture or other peaceful means it was not handed over by (a culture
    /// revolt, a vote's Assign City, a spell, a card's or event's new civilization): the full
    /// squad, whole.
    Flip,
}

/// The old owner's guard squad of a city as it stood when the city changed owner, read before the
/// guards are removed: what a hand-over ([`OwnerChange::HandOver`]) passes on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OldSquad {
    /// Each living guard's damage (of `MAX_HIT_POINTS`), least hurt first.
    pub damage: Vec<i32>,
    /// Its muster progress (`City::guard_muster`).
    pub muster: i32,
}

/// A city's muster as its next turn runs it ([`Game::city_guard_muster`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardMuster {
    /// Its progress toward the next guard (0..100).
    pub percent: i32,
    /// The points it adds at the city's turn (0 when stopped).
    pub per_turn: i32,
    /// The city turns until the next guard (`None` when it adds nothing).
    pub turns: Option<i32>,
    /// Why it adds nothing, if so.
    pub stopped: Option<MusterStop>,
    /// Besieged with its harbour open: at `PORT_SIEGE_HEAL_PERCENT` of the rate.
    pub half: bool,
}

impl Game {
    /// Whether unit `u` is a city guard (its type's `city_guard` rank is above 0).
    pub fn unit_is_city_guard(&self, u: UnitId) -> bool {
        self.d.units[self.units[u].unit_type].city_guard > 0
    }

    /// City `c`'s living guards: its owner's guard units on its plot, in plot order.
    pub fn city_guard_units(&self, c: CityId) -> Vec<UnitId> {
        let owner = self.cities[c].owner;
        // (A test city on no map has none.)
        if self.map.plots.is_empty() {
            return Vec::new();
        }
        self.map.plots[self.city_plot(c)]
            .units
            .iter()
            .copied()
            .filter(|&u| self.units.contains(u) && self.units[u].owner == owner && self.unit_is_city_guard(u) && !self.unit_is_dead(u))
            .collect()
    }

    /// The city guard `u` stands for: the city on its plot, when it is its owner's.
    pub fn unit_guard_city(&self, u: UnitId) -> Option<CityId> {
        if !self.unit_is_city_guard(u) {
            return None;
        }
        let plot = self.unit_plot_opt(u)?;
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == self.units[u].owner)
    }

    /// The percent city `c`'s defence grows its guards' max HP, defence and magic defence by:
    /// its total defence (buildings, culture, the player's modifier, range defence), never
    /// below 0.
    pub fn city_guard_defense(&self, c: CityId) -> i32 {
        self.city_total_defense(c, false).max(0)
    }

    /// City `c`'s guard type (module comment): the highest-ranked of the default type and its
    /// active buildings' `guard_unit`.
    pub fn city_guard_type(&self, c: CityId) -> UnitType {
        let d = self.d;
        let mut best = d.default_guard_unit.expect("no default city guard type (city_guard rank 1)");
        for &b in &d.guard_unit_buildings {
            if let Some(u) = d.buildings[b].guard_unit {
                if d.units[u].city_guard > d.units[best].city_guard && self.city_num_active_building(c, b) > 0 {
                    best = u;
                }
            }
        }
        best
    }

    /// The guards (and, for barbarians, stronghold `UNITAI_CITY_DEFENSE` garrisons) of player
    /// `p`'s cities in area `area` (the barbarians' density counts leave them out, docs/SIEGES.md,
    /// docs/CARDS.md).
    pub fn area_city_guards(&self, area: AreaId, p: PlayerId) -> i32 {
        let barb = self.player_is_barbarian(p);
        self.players[p]
            .cities
            .iter()
            .filter(|&&c| self.cities.contains(c) && self.city_area(c) == area)
            .map(|&c| {
                let plot = self.city_plot(c);
                self.map.plots[plot]
                    .units
                    .iter()
                    .filter(|&&u| {
                        self.units[u].owner == p
                            && (self.unit_is_city_guard(u)
                                || (barb && self.cities[c].wonder.is_some() && self.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)))
                    })
                    .count() as i32
            })
            .sum()
    }

    /// Player `p`'s city guards (units of a guard type), wherever they stand.
    pub fn player_num_city_guards(&self, p: PlayerId) -> i32 {
        self.players[p].units.iter().filter(|&&u| self.units.contains(u) && self.unit_is_city_guard(u)).count() as i32
    }

    /// Creates one guard of type `unit_type` in city `c` with `damage` (the unit's damage, of
    /// `MAX_HIT_POINTS`: a percent of its HP in a battle), in the guards' group, asleep. `None` if a creation hook killed it.
    fn city_create_guard(&mut self, c: CityId, unit_type: UnitType, damage: i32) -> Option<UnitId> {
        let owner = self.cities[c].owner;
        let (x, y) = (self.cities[c].x, self.cities[c].y);
        // The group the city's other guards stand in (one group for all of them).
        let group = self.city_guard_units(c).into_iter().find_map(|g| self.units[g].group);
        let u = self.player_init_unit(owner, unit_type, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        if !self.units.contains(u) {
            return None;
        }
        self.units[u].damage = damage.clamp(0, self.unit_max_hit_points(u) - 1);
        if let Some(g) = group.filter(|&g| self.groups.contains(g) && Some(g) != self.units[u].group) {
            self.unit_join_group(u, Some(g), false);
        }
        if let Some(g) = self.units[u].group {
            self.group_set_activity_type(g, ActivityType::ACTIVITY_SLEEP);
        }
        Some(u)
    }

    /// The full size of city `c`'s guard squad: its owner's squad places (barbarians: the current
    /// barbarian band size), capped at `CITY_GUARDS` (5).
    pub fn city_guard_cap(&self, c: CityId) -> i32 {
        let owner = self.cities[c].owner;
        let places = if self.player_is_barbarian(owner) {
            self.barbarian_band_size()
        } else {
            self.player_squad_places(owner)
        };
        places.min(self.d.defines.city_guards).max(1)
    }

    /// The damage (of `MAX_HIT_POINTS`) of a guard created with `hp_percent` of its HP left (at
    /// least 1 HP).
    fn guard_damage_at(&self, hp_percent: i32) -> i32 {
        let max = self.d.defines.max_hit_points;
        max - (max * hp_percent.clamp(0, 100) / 100).max(1)
    }

    /// Fills city `c`'s guard squad ([`Game::city_guard_cap`]) with whole guards of its type, and
    /// sets its muster to 0 (a founding; the Free City Charter).
    pub fn city_fill_guards(&mut self, c: CityId) {
        self.city_fill_guards_at(c, 0);
    }

    /// Fills city `c`'s guard squad with guards of its type, each created with `damage`, and sets
    /// its muster to 0.
    fn city_fill_guards_at(&mut self, c: CityId, damage: i32) {
        let t = self.city_guard_type(c);
        let full = self.city_guard_cap(c);
        let mut n = self.city_guard_units(c).len() as i32;
        while n < full {
            if self.city_create_guard(c, t, damage).is_none() || !self.cities.contains(c) {
                return;
            }
            n += 1;
        }
        self.cities[c].guard_muster = 0;
    }

    /// City `c`'s guard squad as it stands ([`OldSquad`]), for a change of owner to pass on.
    pub fn city_old_squad(&self, c: CityId) -> OldSquad {
        let mut damage: Vec<i32> = self.city_guard_units(c).iter().map(|&u| self.units[u].damage).collect();
        damage.sort_unstable();
        OldSquad { damage, muster: self.cities[c].guard_muster }
    }

    /// The new owner's guard squad of city `c`, which has just changed hands by `change` (module
    /// comment), of its type: after a conquest full, at `GUARD_CONQUEST_HP_PERCENT` of their HP;
    /// after a flip full and whole (muster 0 for both); after a hand-over `old` as it stood, one
    /// guard for each of the old owner's (the least hurt first, up to the new squad's size), each
    /// with its damage, and its muster progress (0 when the squad is full).
    pub fn city_guards_after_owner_change(&mut self, c: CityId, change: OwnerChange, old: &OldSquad) {
        match change {
            OwnerChange::Flip => self.city_fill_guards_at(c, 0),
            OwnerChange::Conquest => self.city_fill_guards_at(c, self.guard_damage_at(self.d.defines.guard_conquest_hp_percent)),
            OwnerChange::HandOver => {
                let t = self.city_guard_type(c);
                let full = self.city_guard_cap(c) as usize;
                let mut n = self.city_guard_units(c).len();
                for &damage in &old.damage {
                    if n >= full {
                        break;
                    }
                    if self.city_create_guard(c, t, damage).is_none() || !self.cities.contains(c) {
                        return;
                    }
                    n += 1;
                }
                self.cities[c].guard_muster = if n >= full { 0 } else { old.muster };
            }
        }
    }

    /// Removes city `c`'s guards without any kill effect (the old owner's at a change of owner,
    /// razing) and sets its muster to 0.
    pub fn city_remove_guards(&mut self, c: CityId) {
        for u in self.city_guard_units(c) {
            self.unit_remove_quietly(u);
        }
        self.cities[c].guard_muster = 0;
        self.cities[c].guard_type_waits = false;
    }

    /// The type change (module comment): unless city `c` is besieged, its living guards of
    /// another type than its guard type become that type, each keeping its damage.
    pub fn city_sync_guard_type(&mut self, c: CityId) {
        let t = self.city_guard_type(c);
        if self.city_is_besieged(c) {
            if self.city_guard_units(c).iter().any(|&u| self.units[u].unit_type != t) {
                self.cities[c].guard_type_waits = true;
            }
            return;
        }
        self.cities[c].guard_type_waits = false;
        for u in self.city_guard_units(c) {
            if self.units[u].unit_type == t {
                continue;
            }
            let damage = self.units[u].damage;
            self.unit_remove_quietly(u);
            if self.city_create_guard(c, t, damage).is_none() || !self.cities.contains(c) {
                return;
            }
        }
    }

    /// The city's turn for its guards (module comment): the type change, then the muster.
    pub fn city_do_guards(&mut self, c: CityId) {
        self.city_sync_guard_type(c);
        let full = self.city_guard_cap(c);
        let mut n = self.city_guard_units(c).len() as i32;
        if n >= full {
            self.cities[c].guard_muster = 0;
            return;
        }
        if self.city_is_occupation(c) {
            return;
        }
        let besieged = self.city_is_besieged(c);
        if besieged && self.city_harbour(c) != crate::seas::Harbour::Open {
            return;
        }
        let mut rate = (self.d.defines.guard_muster_percent + self.city_guard_muster_change(c)).max(0);
        if besieged {
            rate = rate * self.d.defines.port_siege_heal_percent.max(0) / 100;
        }
        self.cities[c].guard_muster += rate;
        let t = self.city_guard_type(c);
        let damage = self.guard_damage_at(self.d.defines.guard_muster_hp_percent);
        while self.cities[c].guard_muster >= 100 && n < full {
            if self.city_create_guard(c, t, damage).is_none() || !self.cities.contains(c) {
                return;
            }
            self.cities[c].guard_muster -= 100;
            n += 1;
        }
        if n >= full {
            self.cities[c].guard_muster = 0;
        }
    }

    /// City `c`'s muster as [`Game::city_do_guards`] runs it at the city's next turn (read only):
    /// its progress, the points it adds a turn, the turns to the next guard, and why it adds none.
    pub fn city_guard_muster(&self, c: CityId) -> GuardMuster {
        let percent = self.cities[c].guard_muster;
        let stop = |s| GuardMuster { percent, per_turn: 0, turns: None, stopped: Some(s), half: false };
        if self.city_guard_units(c).len() as i32 >= self.city_guard_cap(c) {
            return stop(MusterStop::Full);
        }
        if self.city_is_occupation(c) {
            return stop(MusterStop::Occupation);
        }
        let besieged = self.city_is_besieged(c);
        if besieged && self.city_harbour(c) != crate::seas::Harbour::Open {
            return stop(MusterStop::Besieged);
        }
        let mut rate = (self.d.defines.guard_muster_percent + self.city_guard_muster_change(c)).max(0);
        if besieged {
            rate = rate * self.d.defines.port_siege_heal_percent.max(0) / 100;
        }
        let turns = (rate > 0).then(|| ((100 - percent).max(0) + rate - 1) / rate).map(|t| t.max(1));
        GuardMuster { percent, per_turn: rate, turns, stopped: None, half: besieged }
    }

    /// The calculation of city `c`'s guards' growth with its defence (docs/PLAY_DESIGN.md 4.9), a
    /// line each for the HP, defence and magic defence of its guard type: `HP: 60 × 145% = 87.`
    /// (the percent is 100 + [`Game::city_guard_defense`]; HP as `unit_engage_max_hp` rounds it,
    /// the others at the precision the battle counts in).
    pub fn city_guard_calc(&self, c: CityId) -> Vec<String> {
        use crate::engagement::stats::stat_value;
        let t = self.city_guard_type(c);
        let pct = 100 + self.city_guard_defense(c);
        let base = |s| stat_value(self.d, t, s, 0, 0);
        let hp = base(StatType::Hp);
        let hundredths = |x: i64| if x % 100 == 0 { format!("{}", x / 100) } else { format!("{:.2}", x as f64 / 100.0).trim_end_matches('0').to_string() };
        let mut out = vec![format!("HP: {hp} × {pct}% = {}.", hp as i64 * pct as i64 / 100)];
        for (label, s) in [("Defence", StatType::Defense), ("Magic defence", StatType::MagicDefense)] {
            let v = base(s);
            out.push(format!("{label}: {v} × {pct}% = {}.", hundredths(v as i64 * pct as i64)));
        }
        out
    }

    /// Removes unit `u` without any kill effect: no `ev_unit_killed`, no capture, no fallen record
    /// (Resurrection), no message, no telemetry death; its counters are undone as
    /// [`Game::unit_kill`] undoes them. For city guards (a change of owner, razing, a type change,
    /// a player's death).
    pub fn unit_remove_quietly(&mut self, u: UnitId) {
        if !self.units.contains(u) {
            return;
        }
        self.units[u].capturing_player = None;
        self.unit_kill_as(u, false, None, true);
    }
}
