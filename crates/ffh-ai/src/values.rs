//! Static (game-state independent) valuations derived from game data, computed once.
//! These are AI heuristics, not rules.

use std::sync::OnceLock;

use ffh_data::*;

/// Per-type static values.
pub struct StaticValues {
    /// Rough military strength of a unit type (combat x mobility x extras), 0 for non-combat.
    pub unit_power: IdxVec<UnitType, i32>,
    /// Rough economic value of a building type, independent of the city.
    pub building_value: IdxVec<BuildingType, i32>,
    /// The part of `building_value` a player that ignores food has no use for: food, its modifier,
    /// food kept, and health.
    pub building_food_value: IdxVec<BuildingType, i32>,
    /// What a tech unlocks, by category, for research choice.
    pub tech_unlocks: IdxVec<TechType, TechUnlocks>,
    /// Techs that list this tech as an AND or OR prerequisite.
    pub tech_children: IdxVec<TechType, Vec<TechType>>,
}

#[derive(Clone, Debug, Default)]
pub struct TechUnlocks {
    pub units: Vec<UnitType>,
    pub buildings: Vec<BuildingType>,
    pub builds: Vec<BuildType>,
    pub civics: Vec<CivicType>,
    pub religion: Option<ReligionType>,
    /// Best unit power unlocked (for military research weighting).
    pub best_unit_power: i32,
}

fn unit_power(u: &UnitInfo) -> i32 {
    if u.attack_rating() <= 0 {
        return 0;
    }
    let mut p = u.attack_rating() * 10;
    p += p * (u.moves.max(1) - 1) / 4;
    p += p * (u.first_strikes * 2 + u.chance_first_strikes) / 20;
    p += p * u.withdrawal_probability / 200;
    p
}

/// [`StaticValues::building_food_value`] (`research/unlocks.rs` takes it off).
fn building_food_value(b: &BuildingInfo) -> i32 {
    let food = YieldType::YIELD_FOOD.idx();
    b.yield_change[food] * crate::valuation::STATIC_YIELD_WEIGHTS[food] + b.yield_modifier[food] * crate::valuation::STATIC_YIELD_MODIFIER_WEIGHTS[food] + b.health * 25 + b.food_kept / 2
}

/// The part of [`StaticValues::building_value`] for happiness: in the building's own city, and in
/// all its owner's cities (`research/unlocks.rs` takes it off where they know no unhappiness).
pub(crate) fn happiness_value(b: &BuildingInfo) -> (i32, i32) {
    (b.happiness * 40, b.area_happiness * 30 + b.global_happiness * 60)
}

fn building_value(b: &BuildingInfo) -> i32 {
    let (yw, mw) = (crate::valuation::STATIC_YIELD_WEIGHTS, crate::valuation::STATIC_YIELD_MODIFIER_WEIGHTS);
    let commerce = yw[YieldType::YIELD_COMMERCE.idx()];
    let mut v = building_food_value(b);
    v += b.yield_change[1] * yw[1] + b.yield_change[2] * yw[2];
    v += b.yield_modifier[1] * mw[1] + b.yield_modifier[2] * mw[2];
    v += b.commerce_change.iter().sum::<i32>() * commerce;
    v += b.commerce_modifier.iter().sum::<i32>() * 2;
    let (here, everywhere) = happiness_value(b);
    v += here + everywhere;
    v += b.defense_modifier;
    v += b.free_experience * 10;
    v += b.great_people_rate_change * 15;
    // (`trade_routes` is left out: one more origin opens a route only in some games, which
    // `caravans::building_value` counts.)
    v += b.ai_weight;
    v
}

impl StaticValues {
    fn build(d: &GameData) -> StaticValues {
        let unit_power = IdxVec::from_fn(d.units.len(), |u: UnitType| unit_power(&d.units[u]));
        let building_value = IdxVec::from_fn(d.buildings.len(), |b: BuildingType| building_value(&d.buildings[b]));
        let building_food_value = IdxVec::from_fn(d.buildings.len(), |b: BuildingType| building_food_value(&d.buildings[b]));
        let mut tech_unlocks: IdxVec<TechType, TechUnlocks> = IdxVec::from_elem(TechUnlocks::default(), d.techs.len());
        for (u, info) in d.units.iter_enumerated() {
            // Either the primary or an additional requirement can be the last
            // missing tech. The research preview checks the whole set.
            for t in info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().copied()) {
                let tu = &mut tech_unlocks[t];
                if !tu.units.contains(&u) { tu.units.push(u); }
                tu.best_unit_power = tu.best_unit_power.max(unit_power[u]);
            }
        }
        for (b, info) in d.buildings.iter_enumerated() {
            for t in info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().flatten().copied()) {
                let buildings = &mut tech_unlocks[t].buildings;
                if !buildings.contains(&b) { buildings.push(b); }
            }
        }
        for (r, info) in d.religions.iter_enumerated() {
            if let Some(t) = info.tech_prereq {
                tech_unlocks[t].religion = Some(r);
            }
        }
        for (c, info) in d.civics.iter_enumerated() {
            if let Some(t) = info.tech_prereq {
                tech_unlocks[t].civics.push(c);
            }
        }
        for (b, info) in d.builds.iter_enumerated() {
            if let Some(t) = info.tech_prereq {
                tech_unlocks[t].builds.push(b);
            }
        }
        let mut tech_children: IdxVec<TechType, Vec<TechType>> = IdxVec::from_elem(Vec::new(), d.techs.len());
        for (t, info) in d.techs.iter_enumerated() {
            for &pre in info.prereq_and_techs.iter().chain(info.prereq_or_techs.iter()) {
                if !tech_children[pre].contains(&t) {
                    tech_children[pre].push(t);
                }
            }
        }
        StaticValues { unit_power, building_value, building_food_value, tech_unlocks, tech_children }
    }
}

static VALUES: OnceLock<StaticValues> = OnceLock::new();

pub fn values(d: &GameData) -> &'static StaticValues {
    VALUES.get_or_init(|| StaticValues::build(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_sane() {
        let d = ffh_data::global();
        let v = values(d);
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let axe = d.t::<UnitType>("UNIT_AXEMAN");
        assert!(v.unit_power[axe] > v.unit_power[warrior]);
        let worker = d.t::<UnitType>("UNIT_WORKER");
        assert_eq!(v.unit_power[worker], 0);
        assert!(v.tech_unlocks.iter().any(|t| t.religion.is_some()));
    }
}
