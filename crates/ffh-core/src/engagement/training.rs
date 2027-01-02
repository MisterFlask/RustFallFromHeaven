//! Convert permanent training into the same fighters and pair table used by the live
//! engagement, the forecast and AI combat estimates.
use super::formation::{training::Skills, Fighter, Innate, Side};
use super::stats::HitCtx;
use crate::{game::Game, ids::UnitId};
use ffh_data::*;

impl Game {
    pub(super) fn engage_training(&self, u: UnitId, f: &mut Fighter, ctx: &HitCtx) {
        let d = self.d;
        let unit = &self.units[u];
        let career = self.unit_career(u);
        let caster = unit.summoner.filter(|&id| unit.battle_summon && self.units.contains(id));
        let resist = |key| self.unit_get_damage_type_resist(u, d.t::<DamageType>(key));
        f.skills = Skills {
            primary: career.archetype(d),
            sphere: career
                .primary
                .is_some_and(|p| matches!(d.promotions[p].training, Some(Training::Sphere(..)))),
            mutation: career.mutation,
            commander: caster.map(|id| id.0),
            magic: self.engage_magic_x100(u, true) / 100,
            poison_resist: resist("DAMAGE_POISON"),
            venomous: unit.damage_type_attack[DamageType::DAMAGE_POISON] > 0,
            poisoned: opt_from_i32::<PromotionType>(d.defines.poisoned_promotion).is_some_and(|p| unit.has_promotion[p]),
            living: self.unit_is_alive(u),
            widow: d.units[unit.unit_type].base.type_ == "UNIT_BLACK_WIDOW",
            fire_resist: resist("DAMAGE_FIRE"),
            hunt: 0,
        };
        let mask = |key| 1u64 << (d.t::<UnitCombatType>(key).idx() % 64);
        // A career adds to what the unit's type goes for first (`target_preference`).
        match f.skills.primary {
            Some(Archetype::WitchHunter) => {
                f.skills.hunt = mask("UNITCOMBAT_ADEPT");
                f.prefer |= f.skills.hunt;
            }
            Some(Archetype::Pikeman) => f.prefer |= mask("UNITCOMBAT_MOUNTED"),
            Some(Archetype::Breacher) if f.side == Side::Attacker && !ctx.fields && self.plot_is_city(ctx.to, false, None) => {
                // A siege engine keeps its own splash.
                for (pattern, row) in f.patterns.iter_mut().zip(&f.actions) {
                    if row.kind.melee() {
                        *pattern = AttackPattern::Cleave;
                    }
                }
            }
            _ => {}
        }
        if caster.is_some() {
            // A bound body never takes a second, free opening cast. A named elemental or
            // undead attack is taught by unit type in spells.jsonc.
            f.skills.primary = None;
            f.skills.sphere = false;
            f.skills.mutation = None;
            if let Some(Innate::Damage(sp)) = f.innate {
                // The command uses the summon’s full attack, not the innate spell multiplier.
                f.spell = super::formation::Spell { magic: None, ..sp };
                for row in &mut f.actions {
                    if row.kind != ActionKind::None {
                        row.kind = ActionKind::Spell;
                    }
                }
            }
            f.innate = None;
            f.charms.clear();
            match d.units[unit.unit_type].base.type_.as_str() {
                "UNIT_EARTH_ELEMENTAL" => f.patterns = [AttackPattern::Cleave; ROWS],
                "UNIT_MISTFORM" => {
                    for r in &mut f.actions {
                        if r.kind != ActionKind::None {
                            r.kind = ActionKind::Stab;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Only contextual percentages here (`h` on `side`, `t` on `target_side`). Class specialties
    /// already use damage_vs. Veteran Hunter and Bully are against enemies: not a maddened unit's
    /// own side.
    pub(super) fn specialty_bonus(&self, h: UnitId, t: UnitId, side: Side, target_side: Side, ctx: &HitCtx) -> i32 {
        use Specialty::*;
        let Some(p) = self.unit_career(h).secondary else { return 0 };
        let Some(Training::Specialty(skill)) = self.d.promotions[p].training else {
            return 0;
        };
        let terrain = || self.map.plots[ctx.to].terrain_type.map(|k| self.d.terrains[k].base.type_.as_str());
        match skill {
            VeteranHunter if side != target_side && self.units[t].level > self.units[h].level => 30,
            Bully if side != target_side && self.units[t].level < self.units[h].level => 20,
            HeroSlayer if self.unit_is_hero(t) => 45,
            Banishment
                if self.units[t].battle_summon
                    || self.units[t].duration > 0
                    || ["PROMOTION_DEMON", "PROMOTION_UNDEAD", "PROMOTION_ANGEL", "PROMOTION_ELEMENTAL"]
                        .iter()
                        .any(|name| self.units[t].has_promotion[self.d.t::<PromotionType>(name)]) =>
            {
                35
            }
            _ if ctx.fields => 0,
            CityAssault if side == Side::Attacker && self.plot_is_city(ctx.to, false, None) => 25,
            Woods
                if self.map.plots[ctx.to]
                    .feature_type
                    .is_some_and(|k| self.d.features[k].engagement_forest) =>
            {
                30
            }
            Hills if self.plot_is_hills(ctx.to) => 30,
            Desert if matches!(terrain(), Some("TERRAIN_DESERT" | "TERRAIN_BURNING_SANDS")) => 35,
            Winter if matches!(terrain(), Some("TERRAIN_TUNDRA" | "TERRAIN_SNOW")) => 35,
            _ => 0,
        }
    }
}
