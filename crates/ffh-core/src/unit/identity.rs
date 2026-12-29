//! Cosmetic identities for ordinary people. The name is stored verbatim, so changing
//! owner or editing a civilization's name list cannot rename anyone already in play.
use crate::{game::Game, ids::UnitId, rng::Rng, utils::is_world_unit_class};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitSex {
    #[default]
    Unspecified,
    Male,
    Female,
}

impl Game {
    /// Heroes, great people and scripted characters keep their own identities.
    /// Combat class alone also includes machines, beasts and summoned effects.
    fn unit_takes_name(&self, u: UnitId) -> bool {
        let info = &self.d.units[self.units[u].unit_type];
        if !info.unit_names.is_empty()
            || self.unit_is_hero(u)
            || is_world_unit_class(self.d, self.unit_get_unit_class_type(u))
        {
            return false;
        }
        match info.base.type_.as_str() {
            "UNIT_SETTLER"
            | "UNIT_WORKER"
            | "UNIT_PIONEER"
            | "UNIT_SLAVE"
            | "UNIT_LUTIST"
            | "UNIT_WAR_DRUMMER"
            | "UNIT_PAYMASTER"
            | "UNIT_MASKER"
            | "UNIT_SHADE"
            | "UNIT_DJINN"
            | "UNIT_HILL_GIANT"
            | "UNIT_CLAN_GIANT"
            | "UNIT_RAVENOUS_WEREWOLF"
            | "UNIT_WEREWOLF"
            | "UNIT_GREATER_WEREWOLF" => true,
            "UNIT_SKULD"
            | "UNIT_VERDANDI"
            | "UNIT_CIRCLE_OF_URD"
            | "UNIT_PYRE_ZOMBIE"
            | "UNIT_DISEASED_CORPSE"
            | "UNIT_DROWN"
            | "UNIT_SKELETON"
            | "UNIT_SPECTRE"
            | "UNIT_MISTFORM"
            | "UNIT_ICE_ELEMENTAL"
            | "UNIT_TAR_DEMON"
            | "UNIT_HELLHOUND"
            | "UNIT_MYCONID"
            | "UNIT_HOMUNCULUS"
            | "UNIT_OPHANIM" => false,
            // (Golems, elementals and other fighters without a career are no persons.)
            _ if info.no_promotions => false,
            _ => matches!(
                info.unit_combat_type.map(|c| self.d.type_name(c)),
                Some(
                    "UNITCOMBAT_MELEE"
                        | "UNITCOMBAT_ARCHER"
                        | "UNITCOMBAT_RECON"
                        | "UNITCOMBAT_MOUNTED"
                        | "UNITCOMBAT_DISCIPLE"
                        | "UNITCOMBAT_ADEPT"
                )
            ),
        }
    }

    /// Use the existing birthmark and a local stream, as for training offers. No
    /// draws from combat or map RNG and no dependence on the order units are viewed.
    pub(crate) fn assign_unit_identity(&mut self, u: UnitId) {
        let unit = &self.units[u];
        if !unit.name.is_empty() || !self.unit_takes_name(u) {
            return;
        }
        let mut rng = Rng::new(unit.ai_birthmark as u32 ^ u.0.rotate_left(12) ^ 0x58c9);
        let sex = match self.d.type_name(unit.unit_type) {
            "UNIT_VALKYRIE" | "UNIT_SUCCUBUS" | "UNIT_MOBIUS_WITCH" | "UNIT_COURTESAN" => {
                UnitSex::Female
            }
            "UNIT_SATYR" | "UNIT_SON_OF_THE_INFERNO" => UnitSex::Male,
            _ if rng.get(2, "Unit appearance") == 0 => UnitSex::Male,
            _ => UnitSex::Female,
        };
        let civ = &self.d.civilizations[self.unit_get_civilization_type(u)];
        let names = if sex == UnitSex::Female {
            &civ.female_names
        } else {
            &civ.male_names
        };
        if names.is_empty() {
            return;
        }
        // Avoid names already in the force. After exhausting the list prefer the
        // least frequent, with a random starting point to break ties.
        let mut counts = vec![0u32; names.len()];
        for &id in &self.players[unit.owner].units {
            let other = &self.units[id];
            if other.sex == sex {
                if let Ok(i) = names.binary_search(&other.name) {
                    counts[i] += 1;
                }
            }
        }
        let start = rng.get(names.len() as u16, "Unit name") as usize;
        let pick = (start..names.len())
            .chain(0..start)
            .min_by_key(|&i| counts[i])
            .unwrap();
        self.units[u].sex = sex;
        self.units[u].name = names[pick].clone();
    }
}
