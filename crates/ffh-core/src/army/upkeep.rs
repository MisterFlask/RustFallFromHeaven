//! The soldiers' upkeep curve (this game's own rules; docs/MUSTER.md, section 4).
//!
//! A **soldier** is an army unit ([`Game::unit_is_army_unit`]). Past a flat allowance
//! (`SOLDIER_ALLOWANCE`) each counted soldier costs 1 gold more than the one before, on top of the
//! ordinary unit cost (`player_calculate_unit_cost_breakdown`). Not counted: each city's garrison
//! up to one squad (`ENGAGEMENT_SQUAD_PLACES` places), and each commissioned army up to its
//! commission's squads (`COMMISSION_SQUADS`). Within a garrison or an army the units that fill the
//! fewest places are left out first, so the most units are left out (of those that fill as many, a
//! whole soldier before a goblin). A counted goblin is half a soldier (`soldier_percent` of the
//! race's promotion), the sum rounded up. A unit whose type has `no_upkeep` (the National Guard, the
//! creatures of the Planar Gate) is not in the count at all, and takes no one's place in it.

use std::collections::BTreeMap;

use crate::game::Game;
use crate::ids::*;

/// A player's soldiers as the upkeep curve counts them ([`Game::player_soldier_tally`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoldierTally {
    /// Every soldier of the player, those without upkeep aside.
    pub soldiers: i32,
    /// Its soldiers without upkeep (`UnitInfo::no_upkeep`), in no other number here.
    pub no_upkeep: i32,
    /// Those left out as a city's garrison (one squad a city).
    pub garrison_free: i32,
    /// Those left out as units of a commissioned army (its commission's squads).
    pub commissioned_free: i32,
    /// Of the rest, those that count for a part of a soldier only (the goblins).
    pub partial: i32,
    /// What `partial` takes off the count.
    pub partial_off: i32,
    /// `soldiers - garrison_free - commissioned_free - partial_off`.
    pub counted: i32,
    /// The allowance (`SOLDIER_ALLOWANCE`).
    pub allowance: i32,
    /// The counted soldiers past the allowance.
    pub over: i32,
    /// The curve's cost in gold a turn, before the handicap's percents: `1 + 2 + .. + over`.
    pub cost: i32,
}

/// The units of `units` (the places each fills, what it takes off a whole soldier in percent) left
/// out of the count in `places` places, those that fill the fewest first: how many, and `[units,
/// percent]` of the partial soldiers among them.
fn fit(units: &mut [(i32, i32)], places: i32) -> (i32, [i32; 2]) {
    units.sort_unstable();
    let (mut used, mut n, mut partial) = (0, 0, [0; 2]);
    for &(size, off) in units.iter() {
        if used + size > places {
            break;
        }
        used += size;
        n += 1;
        partial[0] += (off > 0) as i32;
        partial[1] += off;
    }
    (n, partial)
}

impl Game {
    /// The places unit `u` fills in a squad: 2 for a large unit.
    pub fn unit_squad_places(&self, u: UnitId) -> i32 {
        1 + self.d.units[self.units[u].unit_type].large as i32
    }

    /// Does unit `u` cost its owner nothing: neither the ordinary unit cost, nor supply outside the
    /// borders, nor a soldier's place on the curve (`UnitInfo::no_upkeep`)? It takes up space in a squad like any other.
    pub fn unit_has_no_upkeep(&self, u: UnitId) -> bool {
        self.d.units[self.units[u].unit_type].no_upkeep
    }

    /// Is unit `u` a volunteer of the Republic of Ash?
    pub fn unit_is_national_guard(&self, u: UnitId) -> bool {
        self.d.units[self.units[u].unit_type].base.type_ == "UNIT_NATIONAL_GUARD"
    }

    /// What unit `u` counts for on the soldiers' upkeep curve, in percent of a soldier: its race's
    /// `soldier_percent` (the goblins' 50), else 100.
    pub fn unit_soldier_percent(&self, u: UnitId) -> i32 {
        match self.units[u].race.map(|r| self.d.promotions[r].soldier_percent) {
            Some(n) if n > 0 => n,
            _ => 100,
        }
    }

    /// The places a commission covers at maximum squad size: `COMMISSION_SQUADS` squads.
    pub fn commission_places(&self) -> i32 {
        self.d.defines.commission_squads * self.squad_places()
    }

    /// The places a commission covers for player `p`: `COMMISSION_SQUADS` of `p`'s squads.
    pub fn player_commission_places(&self, p: PlayerId) -> i32 {
        self.d.defines.commission_squads * self.player_squad_places(p)
    }

    /// Player `p`'s soldiers as the upkeep curve counts them (module comment). The barbarians
    /// have none.
    pub fn player_soldier_tally(&self, p: PlayerId) -> SoldierTally {
        self.soldier_tally(p, |a| self.armies[a].commissioned)
    }

    /// [`Self::player_soldier_tally`] were the armies `commissioned`, and no others, under a
    /// commission: with the tally as it stands, what commissions save.
    pub fn player_soldier_tally_with(&self, p: PlayerId, commissioned: &[ArmyId]) -> SoldierTally {
        self.soldier_tally(p, |a| commissioned.contains(&a))
    }

    fn soldier_tally(&self, p: PlayerId, commissioned: impl Fn(ArmyId) -> bool) -> SoldierTally {
        let mut t = SoldierTally { allowance: self.d.defines.soldier_allowance, ..SoldierTally::default() };
        if self.player_is_barbarian(p) {
            return t;
        }
        // One pass over its units: the places of each garrison's and each commissioned army's
        // soldiers.
        let mut garrisons: BTreeMap<CityId, Vec<(i32, i32)>> = BTreeMap::new();
        let mut armies: BTreeMap<ArmyId, Vec<(i32, i32)>> = BTreeMap::new();
        let mut partial = [0; 2];
        for &u in &self.players[p].units {
            if !self.unit_is_army_unit(u) {
                continue;
            }
            if self.unit_has_no_upkeep(u) {
                t.no_upkeep += 1;
                continue;
            }
            t.soldiers += 1;
            let off = 100 - self.unit_soldier_percent(u);
            partial[0] += (off > 0) as i32;
            partial[1] += off;
            let size = (self.unit_squad_places(u), off);
            match self.units[u].army.filter(|&a| self.armies.contains(a)) {
                Some(a) if commissioned(a) => armies.entry(a).or_default().push(size),
                Some(_) => {}
                None => {
                    if let Some(c) = self.unit_garrison_city(u) {
                        garrisons.entry(c).or_default().push(size);
                    }
                }
            }
        }
        let (squad, commission) = (self.player_squad_places(p), self.player_commission_places(p));
        for units in garrisons.values_mut() {
            let (n, part) = fit(units, squad);
            t.garrison_free += n;
            partial = [partial[0] - part[0], partial[1] - part[1]];
        }
        for units in armies.values_mut() {
            let (n, part) = fit(units, commission);
            t.commissioned_free += n;
            partial = [partial[0] - part[0], partial[1] - part[1]];
        }
        t.partial = partial[0];
        t.partial_off = partial[1] / 100;
        t.counted = t.soldiers - t.garrison_free - t.commissioned_free - t.partial_off;
        t.over = (t.counted - t.allowance).max(0);
        t.cost = t.over * (t.over + 1) / 2;
        t
    }

    /// The curve's cost for player `p` in gold a turn, before the handicap's percents
    /// ([`SoldierTally::cost`]). A player with no more units than the allowance has no more
    /// soldiers: 0 without counting them (the unit cost is read many times a turn).
    pub fn player_soldier_curve_cost(&self, p: PlayerId) -> i32 {
        if self.player_is_barbarian(p) || self.players[p].units.len() as i32 <= self.d.defines.soldier_allowance {
            return 0;
        }
        self.player_soldier_tally(p).cost
    }

    /// The calculation of player `p`'s curve for a tooltip (docs/PLAY_DESIGN.md 4.9), a line per
    /// step, only the steps that apply: `Soldiers: 58.`, `No upkeep: 20.`, `In garrisons (5 places per city): 12.`,
    /// `In armies (20 places each): 5.`, `Counted: 58 − 12 − 5 = 41.`,
    /// `Goblins (each counts as half): 9 − 4 = 5.` before `Counted` when some do,
    /// `Allowance: 35.`, `Past it: 6. Upkeep: 1 + 2 + … + 6 = 21 gold per turn.` (`Past it: 0.`
    /// when none is). The gold before the handicap's percents.
    pub fn player_soldier_upkeep_calc(&self, p: PlayerId) -> Vec<String> {
        let t = self.player_soldier_tally(p);
        let all = t.soldiers + t.no_upkeep;
        let mut lines = vec![format!("Soldiers: {all}.")];
        let mut counted = all.to_string();
        if t.no_upkeep > 0 {
            lines.push(format!("No upkeep: {}.", t.no_upkeep));
            counted += &format!(" − {}", t.no_upkeep);
        }
        if t.garrison_free > 0 {
            lines.push(format!("In garrisons ({} places per city): {}.", self.player_squad_places(p), t.garrison_free));
            counted += &format!(" − {}", t.garrison_free);
        }
        if t.commissioned_free > 0 {
            lines.push(format!("In armies ({} places each): {}.", self.player_commission_places(p), t.commissioned_free));
            counted += &format!(" − {}", t.commissioned_free);
        }
        if t.partial_off > 0 {
            lines.push(format!("Goblins (each counts as half): {} − {} = {}.", t.partial, t.partial_off, t.partial - t.partial_off));
            counted += &format!(" − {}", t.partial_off);
        }
        if t.no_upkeep > 0 || t.garrison_free > 0 || t.commissioned_free > 0 || t.partial_off > 0 {
            lines.push(format!("Counted: {counted} = {}.", t.counted));
        }
        lines.push(format!("Allowance: {}.", t.allowance));
        let sum = match t.over {
            0 => String::new(),
            1 => "1".to_string(),
            2 => "1 + 2 = 3".to_string(),
            3 => "1 + 2 + 3 = 6".to_string(),
            n => format!("1 + 2 + … + {n} = {}", t.cost),
        };
        lines.push(if t.over == 0 { "Past it: 0.".to_string() } else { format!("Past it: {}. Upkeep: {sum} gold per turn.", t.over) });
        lines
    }
}
