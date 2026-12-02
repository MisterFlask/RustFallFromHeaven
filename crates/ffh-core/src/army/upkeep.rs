//! The soldiers' upkeep curve (this game's own rules; docs/MUSTER.md, section 4).
//!
//! A **soldier** is an army unit ([`Game::unit_is_army_unit`]). Past a flat allowance
//! (`SOLDIER_ALLOWANCE`) each counted soldier costs 1 gold more than the one before, on top of the
//! ordinary unit cost (`player_calculate_unit_cost_breakdown`). Not counted: each city's garrison
//! up to one squad (`ENGAGEMENT_SQUAD_PLACES` places), and each commissioned army up to its
//! commission's squads (`COMMISSION_SQUADS`). Within a garrison or an army the units that fill the
//! fewest places are left out first, so the most units are left out.

use std::collections::BTreeMap;

use crate::game::Game;
use crate::ids::*;

/// A player's soldiers as the upkeep curve counts them ([`Game::player_soldier_tally`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoldierTally {
    /// Every soldier of the player.
    pub soldiers: i32,
    /// Those left out as a city's garrison (one squad a city).
    pub garrison_free: i32,
    /// Those left out as units of a commissioned army (its commission's squads).
    pub commissioned_free: i32,
    /// The rest: `soldiers - garrison_free - commissioned_free`.
    pub counted: i32,
    /// The allowance (`SOLDIER_ALLOWANCE`).
    pub allowance: i32,
    /// The counted soldiers past the allowance.
    pub over: i32,
    /// The curve's cost in gold a turn, before the handicap's percents: `1 + 2 + .. + over`.
    pub cost: i32,
}

/// How many units of `sizes` (the places each fills) fit in `places` places when the units that
/// fill the fewest go first.
fn fit(sizes: &mut [i32], places: i32) -> i32 {
    sizes.sort_unstable();
    let (mut used, mut n) = (0, 0);
    for &size in sizes.iter() {
        if used + size > places {
            break;
        }
        used += size;
        n += 1;
    }
    n
}

impl Game {
    /// The places unit `u` fills in a squad: 2 for a large unit.
    pub fn unit_squad_places(&self, u: UnitId) -> i32 {
        1 + self.d.units[self.units[u].unit_type].large as i32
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
        let mut t = SoldierTally { allowance: self.d.defines.soldier_allowance, ..SoldierTally::default() };
        if self.player_is_barbarian(p) {
            return t;
        }
        // One pass over its units: the places of each garrison's and each commissioned army's
        // soldiers.
        let mut garrisons: BTreeMap<CityId, Vec<i32>> = BTreeMap::new();
        let mut armies: BTreeMap<ArmyId, Vec<i32>> = BTreeMap::new();
        for &u in &self.players[p].units {
            if !self.unit_is_army_unit(u) {
                continue;
            }
            t.soldiers += 1;
            let size = self.unit_squad_places(u);
            match self.units[u].army.filter(|&a| self.armies.contains(a)) {
                Some(a) if self.armies[a].commissioned => armies.entry(a).or_default().push(size),
                Some(_) => {}
                None => {
                    if let Some(c) = self.unit_garrison_city(u) {
                        garrisons.entry(c).or_default().push(size);
                    }
                }
            }
        }
        let (squad, commission) = (self.player_squad_places(p), self.player_commission_places(p));
        t.garrison_free = garrisons.values_mut().map(|sizes| fit(sizes, squad)).sum();
        t.commissioned_free = armies.values_mut().map(|sizes| fit(sizes, commission)).sum();
        t.counted = t.soldiers - t.garrison_free - t.commissioned_free;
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
    /// step, only the steps that apply: `Soldiers: 58.`, `In garrisons (5 places per city): 12.`,
    /// `In commissioned armies (20 places each): 5.`, `Counted: 58 − 12 − 5 = 41.`,
    /// `Allowance: 35.`, `Past it: 6. Upkeep: 1 + 2 + … + 6 = 21 gold per turn.` (`Past it: 0.`
    /// when none is). The gold before the handicap's percents.
    pub fn player_soldier_upkeep_calc(&self, p: PlayerId) -> Vec<String> {
        let t = self.player_soldier_tally(p);
        let mut lines = vec![format!("Soldiers: {}.", t.soldiers)];
        let mut counted = t.soldiers.to_string();
        if t.garrison_free > 0 {
            lines.push(format!("In garrisons ({} places per city): {}.", self.player_squad_places(p), t.garrison_free));
            counted += &format!(" − {}", t.garrison_free);
        }
        if t.commissioned_free > 0 {
            lines.push(format!("In commissioned armies ({} places each): {}.", self.player_commission_places(p), t.commissioned_free));
            counted += &format!(" − {}", t.commissioned_free);
        }
        if t.garrison_free > 0 || t.commissioned_free > 0 {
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
