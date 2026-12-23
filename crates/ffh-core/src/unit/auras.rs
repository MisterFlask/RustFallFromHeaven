//! Auras (this game's; docs/PORTING.md, "Spells without micromanagement"): the sphere buffs that
//! a caster used to cast on its stack each turn (Haste, Courage, Loyalty, Regeneration, Fair
//! Winds, Shadowwalk, Flaming Arrows, Poisoned Blade: `SpellInfo::aura`) are never cast. At the
//! start of its owner's turn (after its units heal and their promotions expire), every living
//! unit of the owner that knows an aura gives its promotions to each unit of the owner on its
//! tile that the spell would affect (the spell's immunities, the promotion's unit combats), until
//! the owner's next turn, and takes from it the promotions the spell removes (Haste: Slow). A unit
//! keeps what an aura gave it in `Unit::aura_promotions`, so the next sync takes back only those,
//! never the same promotion from another source (a lair, a building, its type).
//! Deterministic: units and spells in id order, no RNG.

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;

impl Game {
    /// The aura spells unit `u` knows: those whose promotion, unit, unit class, unit combat,
    /// religion and civilization prerequisites it meets. None for a summon called into a battle.
    pub fn unit_auras(&self, u: UnitId) -> Vec<SpellType> {
        let d = self.d;
        let unit = &self.units[u];
        if unit.battle_summon || self.unit_is_dead(u) {
            return Vec::new();
        }
        let info = &d.units[unit.unit_type];
        let civ = self.player_get_civilization_type(unit.owner);
        d.aura_spells
            .iter()
            .copied()
            .filter(|&s| {
                let spell = &d.spells[s];
                spell.promotion_prereq1.map_or(true, |p| unit.has_promotion[p])
                    && spell.promotion_prereq2.map_or(true, |p| unit.has_promotion[p])
                    && spell.unit_prereq.map_or(true, |t| t == unit.unit_type)
                    && spell.unit_class_prereq.map_or(true, |c| info.unit_class_type == Some(c))
                    && spell.unit_combat_prereq.map_or(true, |c| info.unit_combat_type == Some(c))
                    && spell.religion_prereq.map_or(true, |r| unit.religion == Some(r))
                    && spell.civilization_prereq.map_or(true, |c| civ == Some(c))
            })
            .collect()
    }

    /// The promotions the auras of player `p`'s casters on its tile give unit `u` (module
    /// comment), in id order.
    fn unit_aura_promotions_due(&self, u: UnitId, casters: &[(UnitId, SpellType)]) -> Vec<PromotionType> {
        let d = self.d;
        let mut out: Vec<PromotionType> = Vec::new();
        let Some(combat) = self.unit_get_unit_combat_type(u) else { return out };
        for &(c, s) in casters {
            if self.unit_is_immune_to_spell(u, c, s) {
                continue;
            }
            let info = &d.spells[s];
            for p in [info.add_promotion_type1, info.add_promotion_type2, info.add_promotion_type3].into_iter().flatten() {
                if d.promotions[p].unit_combat[combat] && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    /// The auras of `casters` take from unit `u` the promotions their spells remove (Haste: Slow).
    fn unit_aura_removals(&mut self, u: UnitId, casters: &[(UnitId, SpellType)]) {
        let d = self.d;
        for &(c, s) in casters {
            let info = &d.spells[s];
            for p in [info.remove_promotion_type1, info.remove_promotion_type2, info.remove_promotion_type3].into_iter().flatten() {
                // (Losing a promotion can remove a unit from the game: invisibility next to an enemy.)
                if !self.units.contains(u) || !self.units.contains(c) {
                    break;
                }
                if self.units[u].has_promotion[p] && !self.unit_is_immune_to_spell(u, c, s) {
                    self.unit_set_has_promotion(u, p, false);
                }
            }
        }
    }

    /// Gives unit `to` the promotion `p` of `from`, which lives on in it (Add to Flesh Golem). What
    /// an aura gave `from` is an aura's in `to` too, for the next sync to take back; what `from` has
    /// of its own is `to`'s own, also where `to` had it from an aura.
    pub(crate) fn unit_copy_promotion(&mut self, to: UnitId, from: UnitId, p: PromotionType) {
        if !self.units[from].aura_promotions.contains(&p) {
            self.units[to].aura_promotions.retain(|&q| q != p);
        } else if !self.units[to].has_promotion[p] && !self.units[to].aura_promotions.contains(&p) {
            self.units[to].aura_promotions.push(p);
        }
        if p.i() == self.d.defines.mutated_promotion {
            // The mark alone, as `unit_convert` copies it: the setter would roll new mutations.
            self.units[to].has_promotion[p] = true;
            return;
        }
        self.unit_set_has_promotion(to, p, true);
    }

    /// Gives unit `u` the promotion `p` for good: its own from now on, also where it had it from an
    /// aura, whose next sync would have taken it back.
    pub(crate) fn unit_give_own_promotion(&mut self, u: UnitId, p: PromotionType) {
        self.unit_set_has_promotion(u, p, true);
        if self.units.contains(u) {
            self.units[u].aura_promotions.retain(|&q| q != p);
        }
    }

    /// The auras of player `p` (module comment): each of its units gets the promotions its
    /// tile's casters give, and loses those their spells remove and those an aura gave it that none
    /// gives now.
    pub fn player_sync_auras(&mut self, p: PlayerId) {
        let mut units = self.players[p].units.clone();
        units.sort();
        // The casters by tile: (plot, caster, aura spell).
        let mut casters: Vec<(PlotIdx, UnitId, SpellType)> = Vec::new();
        if !self.d.aura_spells.is_empty() {
            for &u in &units {
                if !self.units.contains(u) {
                    continue;
                }
                let Some(plot) = self.unit_plot_opt(u) else { continue };
                for s in self.unit_auras(u) {
                    casters.push((plot, u, s));
                }
            }
        }
        for u in units {
            if !self.units.contains(u) {
                continue;
            }
            let here: Vec<(UnitId, SpellType)> = match self.unit_plot_opt(u) {
                Some(plot) => casters.iter().filter(|c| c.0 == plot).map(|c| (c.1, c.2)).collect(),
                None => Vec::new(),
            };
            self.unit_aura_removals(u, &here);
            if !self.units.contains(u) {
                continue;
            }
            let due = if here.is_empty() { Vec::new() } else { self.unit_aura_promotions_due(u, &here) };
            let had = std::mem::take(&mut self.units[u].aura_promotions);
            for &promotion in &had {
                if !due.contains(&promotion) && self.units.contains(u) {
                    self.unit_set_has_promotion(u, promotion, false);
                }
            }
            let mut kept: Vec<PromotionType> = Vec::new();
            for promotion in due {
                if !self.units.contains(u) {
                    break;
                }
                // (One it had from an aura may have expired this turn: it is given again.)
                if !self.units[u].has_promotion[promotion] {
                    self.unit_set_has_promotion(u, promotion, true);
                    kept.push(promotion);
                } else if had.contains(&promotion) {
                    kept.push(promotion);
                }
            }
            if self.units.contains(u) {
                self.units[u].aura_promotions = kept;
            }
        }
    }
}
