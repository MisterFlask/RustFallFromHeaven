//! The two permanent level-up choices. Promotions still carry equipment, innate abilities,
//! conditions and one-off grants. Only the ordinary XP menu is replaced.
use super::order_refusal::{AcquireRefusal, PromoteRefusal};
use crate::{game::Game, ids::UnitId, rng::Rng};
use ffh_data::*;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Career {
    pub primary: Option<PromotionType>,
    pub secondary: Option<PromotionType>,
    pub mutation: Option<Mutation>,
}

/// The unit combats some type of which can choose promotion `p` at a level-up; none when no unit
/// can. A land fighter chooses only careers and card promotions, so the rows of the old tree are
/// open to what keeps the old menu ([`Game::unit_uses_training`]): the ships, and the casters
/// that do not channel. The sea's beasts, seldom anyone's, are not counted. The help reads this.
pub fn promotion_pick_combats(d: &GameData, p: PromotionType) -> Vec<UnitCombatType> {
    let info = &d.promotions[p];
    if info.training.is_some() || d.card_promotions.contains(&p) {
        return d.unit_combats.keys().filter(|&c| info.unit_combat[c]).collect();
    }
    if info.min_level == -1 || info.race || info.equipment {
        return Vec::new();
    }
    let naval = d.t::<UnitCombatType>("UNITCOMBAT_NAVAL");
    let adept = d.t::<UnitCombatType>("UNITCOMBAT_ADEPT");
    let channeling = d.t::<PromotionType>("PROMOTION_CHANNELING1");
    // Nobody learns a race: a unit type has a required one from the start or never.
    let races: Vec<PromotionType> = [info.prereq_promotion, info.promotion_prereq_and].into_iter().flatten().filter(|&q| d.promotions[q].race).collect();
    // Nor does a ship learn a rank of Channeling.
    let channels: Vec<PromotionType> = [info.prereq_promotion, info.promotion_prereq_and]
        .into_iter()
        .flatten()
        .filter(|&q| d.promotions[q].base.type_.starts_with("PROMOTION_CHANNELING"))
        .collect();
    let old_menu = |u: UnitType, c: UnitCombatType| {
        c == naval || (c == adept && !d.units[u].free_promotions[channeling] && !crate::ffh::events::is_apprentice_type(d, u))
    };
    d.unit_combats
        .keys()
        .filter(|&c| {
            d.units.keys().any(|u| {
                d.units[u].unit_combat_type == Some(c)
                    && old_menu(u, c)
                    && crate::utils::is_promotion_valid(d, p, u, true)
                    && races.iter().all(|&r| d.units[u].free_promotions[r])
                    && (c != naval || channels.iter().all(|&q| d.units[u].free_promotions[q]))
            })
        })
        .collect()
}

impl Career {
    pub fn archetype(self, d: &GameData) -> Option<Archetype> {
        d.promotions[self.primary?].training?.primary()
    }
}

/// Bias a subset of a civilization's offers. Even its favourites must be legal for the unit,
/// and the rest of the pool always has a chance.
fn weight(civ: &str, a: Archetype) -> i32 {
    use Archetype::*;
    let favoured = match civ {
        "CIVILIZATION_BANNOR" => matches!(a, Pikeman | WitchHunter),
        "CIVILIZATION_LJOSALFAR" => matches!(a, Marksman | Fusillade),
        "CIVILIZATION_HIPPUS" => matches!(a, Abductor | Skirmisher),
        "CIVILIZATION_KHAZAD" | "CIVILIZATION_LUCHUIRP" => matches!(a, Bulwark | Breacher),
        "CIVILIZATION_SVARTALFAR" | "CIVILIZATION_SIDAR" => matches!(a, Duelist | Reaper),
        "CIVILIZATION_DOVIELLO" | "CIVILIZATION_CLAN_OF_EMBERS" => matches!(a, Berserker | Mauler),
        "CIVILIZATION_LANUN" => matches!(a, Harpoonist | Duelist),
        "CIVILIZATION_CALABIM" => matches!(a, Juggernaut | Reaper),
        "CIVILIZATION_ELOHIM" => matches!(a, Physician | Bulwark),
        "CIVILIZATION_MALAKIM" => matches!(a, Skirmisher | Breacher),
        "CIVILIZATION_MERCURIANS" => matches!(a, Pikeman | Physician),
        "CIVILIZATION_KURIOTATES" => matches!(a, Abductor | Juggernaut),
        "CIVILIZATION_GRIGORI" => matches!(a, WitchHunter | Duelist),
        "CIVILIZATION_AMURITES" => matches!(a, WitchHunter | Marksman),
        "CIVILIZATION_BALSERAPHS" => matches!(a, Harpoonist | Abductor),
        "CIVILIZATION_SHEAIM" => matches!(a, Reaper | WitchHunter),
        "CIVILIZATION_INFERNAL" => matches!(a, Berserker | Juggernaut),
        "CIVILIZATION_ILLIANS" => matches!(a, Mauler | Bulwark),
        _ => false,
    };
    if favoured {
        3
    } else {
        1
    }
}

impl Game {
    pub fn unit_career(&self, u: UnitId) -> Career {
        let mut result = Career::default();
        for &p in &self.d.training_promotions {
            if !self.units[u].has_promotion[p] {
                continue;
            }
            match self.d.promotions[p].training {
                Some(Training::Primary(_) | Training::Role(_) | Training::Sphere(..)) => result.primary = Some(p),
                Some(Training::Specialty(_) | Training::SecondSphere(..)) => result.secondary = Some(p),
                Some(Training::Mutation(m)) => result.mutation = Some(m),
                None => unreachable!(),
            }
        }
        result
    }

    /// Ordinary land fighters including the arcane line. Keep the old naval and air menus (the
    /// Airship, a land unit of the ships' class, has the ships').
    pub fn unit_uses_training(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        let ty = &self.d.units[unit.unit_type];
        if !self.unit_engages_on_land(u)
            || ty.stats.is_none()
            || ty.unit_combat_type.is_none()
            || ty.no_experience
            || ty.no_promotions
            || self.unit_is_ship(u)
            || unit.battle_summon
            || self.unit_is_city_guard(u)
        {
            return false;
        }
        // Card units with their own spell menu (e.g. the Homunculus) do not channel.
        // An Apprentice waits for its upgrade and keeps the XP it has earned.
        !self.unit_is_training_caster(u)
            || unit.has_promotion[self.d.t::<PromotionType>("PROMOTION_CHANNELING1")]
            || crate::ffh::events::is_apprentice_type(self.d, unit.unit_type)
    }

    pub fn unit_is_training_caster(&self, u: UnitId) -> bool {
        self.unit_get_unit_combat_type(u)
            .is_some_and(|c| self.d.unit_combats[c].base.type_ == "UNITCOMBAT_ADEPT")
    }

    /// A late choice receives all the levels it missed. Free picks can unlock either slot early.
    pub fn unit_training_options(&self, u: UnitId) -> Vec<PromotionType> {
        if !self.unit_uses_training(u) {
            return Vec::new();
        }
        self.training_options(u, self.unit_career(u))
    }

    /// The role a unit type starts with in place of an archetype (docs/PROMOTIONS.md, "Fixed roles").
    pub fn unit_type_role(&self, ty: UnitType) -> Option<PromotionType> {
        let d = self.d;
        d.training_promotions
            .iter()
            .copied()
            .find(|&p| d.units[ty].free_promotions[p] && matches!(d.promotions[p].training, Some(Training::Role(_))))
    }

    /// Permanent requirements, shared by the draft and conversion. A veteran need not
    /// roll the same offer twice, and losing a mana source doesn't revoke a sphere.
    pub fn training_fits_type(&self, ty: UnitType, p: PromotionType) -> bool {
        let info = &self.d.promotions[p];
        match info.training {
            Some(Training::Role(_)) => return self.d.units[ty].free_promotions[p],
            Some(Training::Primary(_)) if self.unit_type_role(ty).is_some() => return false,
            _ => {}
        }
        if self.d.units[ty].no_promotions {
            return false;
        }
        let heals = || self.d.engage_rows(ty).iter().any(|r| r.kind == ActionKind::Heal);
        self.d.units[ty].unit_combat_type.is_some_and(|class| info.unit_combat[class])
            && match info.training {
                Some(Training::Primary(Archetype::Physician)) => heals(),
                // A healer stands behind the front and seldom attacks: it would hunt no one,
                // and draw the charges onto the weakest body in the squad.
                Some(Training::Primary(Archetype::WitchHunter | Archetype::Pikeman)) => !heals(),
                _ => true,
            }
    }

    fn training_options(&self, u: UnitId, career: Career) -> Vec<PromotionType> {
        let d = self.d;
        let unit = &self.units[u];
        let first = career.primary.is_none();
        if (!first && career.secondary.is_some()) || (unit.free_promotion_pick <= 0 && unit.level < if first { 2 } else { 3 }) {
            return Vec::new();
        }
        let caster = self.unit_is_training_caster(u);
        if caster && !unit.has_promotion[d.t::<PromotionType>("PROMOTION_CHANNELING1")] {
            return Vec::new(); // An Apprentice keeps the choice until it upgrades.
        }
        let civ = &d.civilizations[self.unit_get_civilization_type(u)].base.type_;
        let mut pool = Vec::new();
        for &p in &d.training_promotions {
            let info = &d.promotions[p];
            if unit.has_promotion[p] || !self.training_fits_type(unit.unit_type, p) {
                continue;
            }
            let Some(training) = info.training else { continue };
            if first != training.primary().is_some() {
                continue;
            }
            let w = match training {
                Training::Primary(a) if !caster => weight(civ, a),
                Training::Specialty(_) if !caster => 1,
                Training::Sphere(a, rank) | Training::SecondSphere(a, rank) if caster => {
                    if career.archetype(d) == Some(a) {
                        continue;
                    }
                    if !d.promotions[rank]
                        .bonus_prereq
                        .is_some_and(|b| self.player_has_bonus(unit.owner, b))
                    {
                        continue;
                    }
                    1
                }
                _ => continue,
            };
            pool.push((p, w));
        }
        if caster {
            return pool.into_iter().map(|(p, _)| p).collect();
        }

        // The synchronized birthmark is saved. Merely opening a menu must never draw game RNG.
        let mut rng = Rng::new(unit.ai_birthmark as u32 ^ if first { 0xaba1 } else { 0x71d9 });
        let mut result = Vec::new();
        while !pool.is_empty() && result.len() < 3 {
            let mut pick = rng.get_i(pool.iter().map(|&(_, w)| w).sum(), "Training");
            let index = pool
                .iter()
                .position(|&(_, w)| {
                    pick -= w;
                    pick < 0
                })
                .unwrap();
            result.push(pool.remove(index).0);
        }
        result
    }

    /// Card technologies are separate grants. After the two career decisions a veteran
    /// may take one unlocked card ability, using its own class, level and spell restrictions.
    /// The card never costs a level or provides a third sphere.
    pub fn unit_promotion_options(&self, u: UnitId) -> Vec<PromotionType> {
        if !self.unit_uses_training(u) {
            return Vec::new();
        }
        let career = self.unit_career(u);
        if career.primary.is_none() || career.secondary.is_none() {
            return self.training_options(u, career);
        }
        let d = self.d;
        let unit = &self.units[u];
        if unit.wonder_promotion_spent || d.card_promotions.iter().any(|&p| unit.has_promotion[p]) {
            return Vec::new();
        }
        let class = self.unit_get_unit_combat_type(u).unwrap();
        d.card_promotions
            .iter()
            .copied()
            .filter(|&p| {
                let info = &d.promotions[p];
                info.unit_combat[class]
                    && (info.magic.revive <= 0 || self.unit_heals_in_battle(u))
                    && self.team_is_has_tech(self.unit_get_team(u), info.tech_prereq)
                    && self.unit_can_acquire_promotion(u, p)
            })
            .collect()
    }

    /// Whether unit `u` heals others in a battle (what the Halo's revival follows): by a HEAL action
    /// of its rows or a healing battle spell it knows.
    fn unit_heals_in_battle(&self, u: UnitId) -> bool {
        self.d.engage_rows(self.units[u].unit_type).iter().any(|r| r.kind == ActionKind::Heal) || self.unit_battle_spells(u).heal.is_some()
    }

    pub(crate) fn training_refusal(&self, u: UnitId, p: PromotionType) -> Option<PromoteRefusal> {
        if self.units[u].has_promotion[p] {
            return Some(PromoteRefusal::Acquire(p, AcquireRefusal::Has));
        }
        if (self.d.promotions[p].training.is_none() && !self.d.card_promotions.contains(&p)) || !self.unit_promotion_options(u).contains(&p)
        {
            return Some(PromoteRefusal::Acquire(p, AcquireRefusal::NotPickable));
        }
        None
    }

    pub(crate) fn advance_training(&mut self, u: UnitId) {
        // Level, XP gates and growth are independent of selection, including a mage waiting
        // for another mana type and a veteran who has already made both choices.
        while self.units[u].experience >= self.unit_experience_needed(u).max(1) {
            self.unit_change_level(u, 1);
            let damage = self.units[u].damage;
            if damage >= 2 && !self.unit_is_dead(u) {
                self.unit_change_damage(u, -(damage / 2), None);
            }
        }
        self.refresh_training_choices(u);
    }

    /// A transfer or resurrection restores an existing level and damage. Merely restoring
    /// a unit must not cash in pending XP (and heal it) under a different owner's XP curve.
    pub(crate) fn refresh_training_choices(&mut self, u: UnitId) {
        self.unit_set_promotion_ready(u, !self.unit_promotion_options(u).is_empty());
    }

    /// Unit `u` gains promotion `p`; a career's sphere with the ranks its Channeling allows.
    pub fn unit_train(&mut self, u: UnitId, p: PromotionType) {
        self.unit_set_has_promotion(u, p, true);
        if let Some(first) = self.d.promotions[p].training.and_then(Training::sphere) {
            self.learn_sphere(u, first);
        }
    }

    fn learn_sphere(&mut self, u: UnitId, first: PromotionType) {
        let d = self.d;
        let mut rank = first;
        for channel in ["PROMOTION_CHANNELING1", "PROMOTION_CHANNELING2", "PROMOTION_CHANNELING3"] {
            if !self.units[u].has_promotion[d.t::<PromotionType>(channel)] {
                break;
            }
            self.unit_set_has_promotion(u, rank, true);
            let Some(next) = d.promotions[rank].promotion_next_level else {
                break;
            };
            rank = next;
        }
    }

    /// Resolve after conversion's promotion copy so an existing mutation cannot be rerolled.
    pub(crate) fn advance_spheres(&mut self, u: UnitId) {
        let career = self.unit_career(u);
        for p in [career.primary, career.secondary].into_iter().flatten() {
            if let Some(first) = self.d.promotions[p].training.and_then(Training::sphere) {
                self.learn_sphere(u, first);
            }
        }
    }

    /// Copy the permanent result before the rank, so restoring the rank consumes no RNG.
    pub(crate) fn inherit_mutation(&mut self, u: UnitId, from: UnitId) {
        let d = self.d;
        if let Some(p) = d
            .training_promotions
            .iter()
            .copied()
            .find(|&p| self.units[from].has_promotion[p] && matches!(d.promotions[p].training, Some(Training::Mutation(_))))
        {
            self.unit_set_has_promotion(u, p, true);
        }
    }

    pub(crate) fn grant_chaos_mutation(&mut self, u: UnitId) {
        let d = self.d;
        if !self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_CHAOS2")] || self.unit_career(u).mutation.is_some() {
            return;
        }
        let n = self.soren_rand_num(Mutation::ALL.len() as i32, "Chaos II mutation") as usize;
        let p = d
            .training_promotions
            .iter()
            .copied()
            .find(|&p| d.promotions[p].training == Some(Training::Mutation(Mutation::ALL[n])))
            .expect("all mutations have a promotion");
        self.unit_set_has_promotion(u, p, true);
    }
}
