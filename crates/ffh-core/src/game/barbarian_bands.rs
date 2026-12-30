//! Barbarian bands (docs/BARBARIANS.md; this game's rule, the owner's decision, 2026-11-29: "have
//! barbs start arriving in groups tuned to the turn number"; the details the lead's). Barbarians
//! set out in bands, whatever raised them: several units on one plot, as one selection group and
//! one loose squad, the band's size growing with the turn. The mass is FFH2's: no more barbarian
//! units are made than FFH2's rules make, in expectation; they arrive together.
//!
//! - **Size** ([`Game::barbarian_band_size`]): `BARBARIAN_BAND_SIZE` on the first turn barbarians
//!   may appear (and before it), one more every `BARBARIAN_BAND_TURNS` turns (both turn counts
//!   scaled by the game speed's `barb_percent`), at most `BARBARIAN_BAND_MAX` and the squad's
//!   places.
//! - **The wilderness** ([`barbarian_bands_this_turn`], `Game::create_barbarian_units`): whole
//!   bands only, when an area lacks at least a band's worth of its quota.
//! - **Lairs** ([`Game::plot_spawn_lair_band`], `plot_do_turn`): a lair of non-animals spawns a
//!   band of its unit at the chance divided by the band's size.
//! - **Barbarian cities**: their raiders muster in the city until they are a band (ffh-ai).
//! - **What** ([`barbarian_band_rows`], [`Game::create_barbarian_band`]): a wilderness band of `n`
//!   has `(n - 1) / 2` back units when `n >= 3`, the rest front units; one front type and one
//!   back type are drawn per band with the barbarians' usual draw.

use crate::defs::{RANDPLOT_ADJACENT_LAND, RANDPLOT_NOT_VISIBLE_TO_CIV, RANDPLOT_PASSIBLE};
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// The wilderness bands a land area gets this turn, `(bands, n)`: the area's `quota`
/// (unowned plots / the handicap's plots per barbarian unit), `needed` (the quota less the
/// barbarians' non-animal units there) and the turn's band `size`. A band is `n = min(size,
/// quota)` units; when `needed >= n` (and `n >= 1`) the area gets `max(1, (needed / 6 + 1) / n)`
/// bands, FFH2's `needed / 6 + 1` units a turn in whole bands, else none. No partial band, and no
/// band of one unless the whole quota is one.
pub fn barbarian_bands_this_turn(needed: i32, quota: i32, size: i32) -> (i32, i32) {
    let n = size.min(quota);
    if n < 1 || needed < n {
        return (0, n.max(0));
    }
    (((needed / 6 + 1) / n).max(1), n)
}

/// [`Game::barbarian_band_size`]'s rule: `base` + `past` turns (since the first barbarian turn;
/// none before it) / `step` turns (at least 1), clamped to `base` .. min(`max`, `places`), at
/// least 1 (and never above the squad's places, whatever `base` says).
pub fn barbarian_band_size_of(past: i32, step: i32, base: i32, max: i32, places: i32) -> i32 {
    let hi = max.min(places).max(1);
    let base = base.max(1).min(hi);
    (base + past.max(0) / step.max(1)).min(hi)
}

/// A band of `n` units as `(front, back)`: `(n - 1) / 2` back units for `n >= 3` (3 -> 1,
/// 4 -> 1, 5 -> 2), none for a smaller band.
pub fn barbarian_band_rows(n: i32) -> (i32, i32) {
    let back = if n >= 3 { (n - 1) / 2 } else { 0 };
    (n - back, back)
}

/// Which row a band's draw is for: the front (types whose first rank preference is the front
/// row) or the back (every other type).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum BandRow {
    Front,
    Back,
}

impl Game {
    /// The first turn barbarians may appear: the handicap's `barbarian_creation_turns_elapsed`
    /// scaled by the game speed's `barb_percent` (in elapsed game turns).
    pub fn barbarian_first_turn(&self) -> i32 {
        let d = self.d;
        d.handicaps[self.handicap].barbarian_creation_turns_elapsed * d.game_speeds[self.game_speed_type()].barb_percent / 100
    }

    /// The size of a barbarian band this turn (module comment): `BARBARIAN_BAND_SIZE` + (elapsed
    /// turns - the first barbarian turn) / (`BARBARIAN_BAND_TURNS` x `barb_percent` / 100),
    /// clamped to `BARBARIAN_BAND_SIZE` .. min(`BARBARIAN_BAND_MAX`, `ENGAGEMENT_SQUAD_PLACES`)
    /// (at least 1). At Noble and Normal speed: 2 from turn 35, 3 from 75, 4 from 115, 5 from 155.
    pub fn barbarian_band_size(&self) -> i32 {
        let d = self.d;
        let defs = &d.defines;
        let step = defs.barbarian_band_turns * d.game_speeds[self.game_speed_type()].barb_percent / 100;
        let past = self.elapsed_game_turns - self.barbarian_first_turn();
        barbarian_band_size_of(past, step, defs.barbarian_band_size, defs.barbarian_band_max, defs.engagement_squad_places)
    }

    /// The barbarians' draw of a unit type (C++ `createBarbarianUnits`' selection loop): over the
    /// unit classes in order, every valid type draws `1 + rand(1000)` ("Barb Unit Selection"), +200
    /// with the unit AI `unit_ai`; the highest wins. Valid: the barbarians' type of the class,
    /// that attacks and is not defensive only, not a world-unique class, of the area's domain
    /// (`water`), trainable by the barbarians, its bonuses' trade techs known; and, for a band's
    /// draw, of the row asked for (`row`).
    fn barbarian_draw_unit(&mut self, water: bool, unit_ai: UnitAIType, row: Option<BandRow>) -> Option<UnitType> {
        let d = self.d;
        let barbarian = self.barbarian_player();
        let barbarian_team = self.barbarian_team();
        let barbarian_civ = self.player_get_civilization_type(barbarian)?;
        let mut best_unit = None;
        let mut best_value = 0;
        for unit_class in d.unit_classes.keys() {
            let Some(loop_unit) = d.civ_unit(barbarian_civ, unit_class) else {
                continue;
            };
            let unit = &d.units[loop_unit];

            let mut valid = unit.attack_rating() > 0 && !unit.only_defensive;

            // FfH: Added by Kael 08/14/2007
            if d.unit_classes[unit_class].max_global_instances == 1 {
                valid = false;
            }
            // FfH: End Add

            if valid {
                if water && unit.domain_type != Some(DomainType::DOMAIN_SEA) {
                    valid = false;
                } else if !water && unit.domain_type != Some(DomainType::DOMAIN_LAND) {
                    valid = false;
                }
            }

            // A band's row: the front takes the types whose first rank preference is the front.
            if valid {
                if let Some(row) = row {
                    let front = d.engage_row_order(loop_unit)[0] == 0;
                    if front != (row == BandRow::Front) {
                        valid = false;
                    }
                }
            }

            if valid && !self.player_can_train(barbarian, loop_unit, false, false, false) {
                valid = false;
            }

            if valid {
                if let Some(bonus) = unit.prereq_and_bonus {
                    if !self.team_is_has_tech(barbarian_team, d.bonuses[bonus].tech_city_trade) {
                        valid = false;
                    }
                }
            }

            if valid {
                let mut found = false;
                let mut requires = false;
                // (`prereq_or_bonuses` lists only the non-NONE slots.)
                for &bonus in &unit.prereq_or_bonuses {
                    if let Some(tech) = d.bonuses[bonus].tech_city_trade {
                        requires = true;

                        if self.team_is_has_tech(barbarian_team, Some(tech)) {
                            found = true;
                            break;
                        }
                    }
                }

                if requires && !found {
                    valid = false;
                }
            }

            if valid {
                let mut value = 1 + self.soren_rand_num(1000, "Barb Unit Selection");

                if unit.unit_ai_type[unit_ai] {
                    value += 200;
                }

                if value > best_value {
                    best_unit = Some(loop_unit);
                    best_value = value;
                }
            }
        }
        best_unit
    }

    /// One barbarian unit for a water area (or anything not a band): C++ `createBarbarianUnits`'
    /// body for one unit. Its plot is drawn first (`map_sync_rand_plot`), then its type
    /// ([`Game::barbarian_draw_unit`]). The unit made, if any.
    pub(crate) fn create_barbarian_single(&mut self, area: AreaId, water: bool, unit_ai: UnitAIType) -> Option<UnitId> {
        let d = self.d;
        let plot = self.map_sync_rand_plot(RANDPLOT_NOT_VISIBLE_TO_CIV | RANDPLOT_ADJACENT_LAND | RANDPLOT_PASSIBLE, Some(area), d.defines.min_barbarian_starting_distance, 100)?;
        let unit = self.barbarian_draw_unit(water, unit_ai, None)?;
        let (x, y) = self.map.xy(plot);
        let barbarian = self.barbarian_player();
        Some(self.player_init_unit(barbarian, unit, x, y, Some(unit_ai), None))
    }

    /// A band of `n` barbarian units in land area `area` (module comment), with unit AI
    /// `UNITAI_ATTACK`. The RNG draws, in this order: the plot (`map_sync_rand_plot`, as a single
    /// unit's plot is found); the front type ([`Game::barbarian_draw_unit`] over the front types);
    /// the back type (over the other types), drawn only when the band has back units or no front
    /// type was found. With no back type the band is all front units, with no front type all back
    /// units, with neither nothing is made. The front units are made first, then the back units,
    /// all on the plot; they are joined into the first unit's group (a front unit at its head)
    /// and the barbarians' squads are synced, so the band stands as one loose squad with its front
    /// units in the front row. The band's units (empty: none made).
    pub fn create_barbarian_band(&mut self, area: AreaId, n: i32) -> Vec<UnitId> {
        let d = self.d;
        if n <= 0 {
            return Vec::new();
        }
        let Some(plot) = self.map_sync_rand_plot(RANDPLOT_NOT_VISIBLE_TO_CIV | RANDPLOT_ADJACENT_LAND | RANDPLOT_PASSIBLE, Some(area), d.defines.min_barbarian_starting_distance, 100) else {
            return Vec::new();
        };
        self.create_barbarian_band_at(plot, n)
    }

    /// [`Game::create_barbarian_band`] on a plot already chosen (a land plot): the draws of its
    /// types and what follows. (A staged scene puts a band in view of a city with it.)
    pub fn create_barbarian_band_at(&mut self, plot: PlotIdx, n: i32) -> Vec<UnitId> {
        if n <= 0 {
            return Vec::new();
        }
        let unit_ai = UnitAIType::UNITAI_ATTACK;
        let (front_n, back_n) = barbarian_band_rows(n);
        let front = self.barbarian_draw_unit(false, unit_ai, Some(BandRow::Front));
        let back = if back_n > 0 || front.is_none() { self.barbarian_draw_unit(false, unit_ai, Some(BandRow::Back)) } else { None };
        let types: Vec<UnitType> = match (front, back) {
            (Some(f), Some(b)) => std::iter::repeat_n(f, front_n as usize).chain(std::iter::repeat_n(b, back_n as usize)).collect(),
            (Some(f), None) => vec![f; n as usize],
            (None, Some(b)) => vec![b; n as usize],
            (None, None) => return Vec::new(),
        };
        self.barbarian_band_of(plot, &types)
    }

    /// A lair's band: `size` units of the lair on `p`'s `unit` (not an animal), `UNITAI_ATTACK`,
    /// one group and one squad ([`Game::band_of`]), of the lair's faction. `plot_do_turn` calls it at the
    /// lair's chance divided by the size.
    pub fn plot_spawn_lair_band(&mut self, p: PlotIdx, unit: UnitType, size: i32) -> Vec<UnitId> {
        self.band_of(self.plot_lair_faction(p).unwrap_or(self.wild_player_for(unit)), p, &vec![unit; size.max(1) as usize])
    }

    /// [`Game::band_of`] for the barbarians.
    pub fn barbarian_band_of(&mut self, plot: PlotIdx, types: &[UnitType]) -> Vec<UnitId> {
        self.band_of(self.barbarian_player(), plot, types)
    }

    /// Player `p`'s units of `types` made on `plot` in that order with `UNITAI_ATTACK`, joined into
    /// the first one's group, which the first unit made heads; then `p`'s squads are synced, so
    /// they stand as one loose squad. The units made.
    pub fn band_of(&mut self, p: PlayerId, plot: PlotIdx, types: &[UnitType]) -> Vec<UnitId> {
        let (x, y) = self.map.xy(plot);
        let mut units: Vec<UnitId> = Vec::new();
        for &t in types {
            let u = self.player_init_unit(p, t, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
            // (A creation hook could kill it.)
            if self.units.contains(u) {
                units.push(u);
            }
        }
        // One group, headed by the first unit made (a front unit when there is one).
        if let Some(head_group) = units.first().and_then(|&h| self.units[h].group) {
            for &u in &units[1..] {
                if self.units[u].group != Some(head_group) && self.unit_can_join_group(u, plot, head_group) {
                    let old = self.units[u].group;
                    self.unit_join_group(u, Some(head_group), false);
                    if let Some(old) = old.filter(|&o| self.groups.contains(o) && self.groups[o].units.is_empty()) {
                        self.group_kill(old);
                    }
                }
            }
            // The group's order puts a unit that withdraws or does collateral damage first
            // (`group_add_unit`): the first unit made, a front unit, heads the band.
            let list = &mut self.groups[head_group].units;
            if let Some(i) = list.iter().position(|&u| u == units[0]) {
                let h = list.remove(i);
                list.insert(0, h);
            }
        }
        // The squads follow (the barbarians have no armies: this is the squad sync).
        self.player_army_sync(p);
        // Units arrive in their best row, so a band of four or five of one front type would
        // stand in two squads: dealt into as few as hold them (one, within the squad's places).
        if units.len() > 1 {
            let _ = self.squad_auto_sort_body(p, plot, crate::army::SquadBody::Loose);
        }
        units
    }
}
